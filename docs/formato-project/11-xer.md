# 11. Primavera P6: el formato XER

XER es la exportación de texto de Oracle Primavera P6: un volcado de tablas de su base de datos. Los nombres de tablas
y columnas son los del esquema de P6, que Oracle documenta («P6 EPPM/Professional Database Schema» y la guía de
importación y exportación). Aquí se dice qué tablas y columnas hacen falta y cómo se obtiene de ellas el modelo de
salida, que piensa en términos de Project (tareas, resúmenes, holguras), no de P6.

Verificación: el lector actual, construido con estas reglas, coincide con la referencia en las 7 muestras XER del
juego de pruebas. Este documento **no** se comprobó con un lector independiente; los ejemplos literales salen de
`PredecessorCalendar.xer`.

## 1. Forma general

- Texto, una línea por registro, campos separados por **tabulador**. Fin de línea CR LF o LF.
- Codificación: la página de códigos de Windows del equipo que exportó (normalmente 1252). Regla práctica: BOM de UTF-8
  → UTF-8; si todo el archivo es UTF-8 válido → UTF-8; si no → Windows-1252.
- El primer campo de cada línea dice qué es:

| Marca | Significado |
|---|---|
| `ERMHDR` | Cabecera del archivo (primera línea) |
| `%T` | Empieza una tabla; el segundo campo es su nombre |
| `%F` | Nombres de las columnas de la tabla actual |
| `%R` | Una fila de la tabla actual (valores en el orden de `%F`) |
| `%E` | Fin del archivo |

- Cabecera: `ERMHDR`, versión de P6, fecha de exportación, «Project», usuario, nombre del usuario, base de datos,
  módulo y **moneda por defecto** (el noveno campo, p. ej. `USD`).

  Ejemplo: `ERMHDR ⇥ 8.2.0 ⇥ 2020-03-17 ⇥ Project ⇥ admin ⇥ Primavera Admin ⇥ dbxDatabaseNoName ⇥ Project Management ⇥ USD`

- Comillas: un valor que empieza por comilla doble se extiende hasta la comilla de cierre; `""` es una comilla
  literal. Dentro de los textos, el carácter de código 127 (`0x7F`) representa un salto de línea.
- Una fila puede traer menos valores que columnas (faltan los últimos): se toman como vacíos. Un valor vacío es «sin
  valor». Los nombres de tabla se comparan sin distinguir mayúsculas.
- Las columnas se buscan **por nombre**, nunca por posición: cada versión de P6 añade columnas.

Tipos de valor:

| Tipo | Formato |
|---|---|
| Fecha y hora | `AAAA-MM-DD hh:mm` (hay que aceptar también segundos y solo fecha) |
| Número | Con el separador decimal y de miles de la **moneda por defecto**: fila de `CURRTYPE` cuyo `curr_short_name` es la moneda de la cabecera; columnas `decimal_symbol` y `digit_group_symbol`. Por defecto, punto y coma |
| Duraciones y holguras | Números en **horas** (columnas `…_hr_cnt`) |
| Cantidades de trabajo | Números en horas (columnas `…_qty`) |
| Indicadores | `Y` / `N` |
| Enumerados | Códigos de texto con prefijo: `TT_Task`, `PR_FS`, `CS_MSO`… |

## 2. Tablas que se usan

| Tabla | Contenido | Columnas necesarias |
|---|---|---|
| `CURRTYPE` | Monedas | `curr_short_name`, `curr_symbol`, `decimal_symbol`, `digit_group_symbol` |
| `PROJECT` | Proyectos | `proj_id`, `proj_short_name`, `export_flag`, `clndr_id`, `plan_start_date`, `scd_end_date`, `last_recalc_date`, `create_date`, `critical_drtn_hr_cnt`, `critical_path_type`, `name_sep_char`, `sum_base_proj_id` |
| `SCHEDOPTIONS` | Opciones de programación | `proj_id`, `sched_float_type` |
| `CALENDAR` | Calendarios | `clndr_id`, `clndr_name`, `base_clndr_id`, `default_flag`, `clndr_data` |
| `PROJWBS` | Estructura de desglose (EDT) | `wbs_id`, `proj_id`, `parent_wbs_id`, `seq_num`, `wbs_short_name`, `wbs_name`, `anticip_end_date` |
| `TASK` | Actividades | ver § 5 |
| `TASKPRED` | Relaciones | `proj_id`, `task_id`, `pred_task_id`, `pred_type`, `lag_hr_cnt` |
| `RSRC` | Recursos | `rsrc_id`, `rsrc_name`, `rsrc_type`, `email_addr`, `rsrc_notes`, `clndr_id` |
| `RSRCRATE` | Tarifas de recurso | `rsrc_id`, `start_date`, `cost_per_qty`, `cost_per_qty2`, `max_qty_per_hr` |
| `ROLES`, `ROLERATE` | Roles y sus tarifas | `role_id`, `role_name`, `role_descr`; tarifas como `RSRCRATE` |
| `TASKRSRC` | Asignaciones | `taskrsrc_id`, `proj_id`, `task_id`, `rsrc_id`, `role_id`, `target_qty_per_hr`, `act_reg_qty`, `act_ot_qty`, `remain_qty`, `act_reg_cost`, `act_ot_cost`, `remain_cost`, `target_cost`, `act_start_date`, `act_end_date`, `restart_date`, `reend_date`, `target_start_date`, `target_end_date` |
| `WBSMEMO`, `TASKMEMO` | Notas | `wbs_id` / `task_id`, `wbs_memo` / `task_memo` |
| `UDFTYPE`, `UDFVALUE` | Campos definidos por el usuario | § 9 |

Una tabla que falta se trata como vacía.

**Qué proyecto.** Un XER puede traer varios proyectos. Se lee el que tiene `export_flag` = `Y`; si ninguno, el
primero. De las tablas con columna `proj_id` solo se usan las filas de ese proyecto. Si no hay tabla `PROJECT` ni
actividades, el archivo no tiene nada que leer.

Propiedades del proyecto: título = `proj_short_name` (salvo lo dicho en § 6); creación = `create_date`; fecha de
estado = `last_recalc_date`; moneda = `curr_symbol` de la moneda por defecto; minutos por día 480, por semana 2400,
días por mes 20; comienzo y fin del proyecto = el menor comienzo y el mayor fin de sus tareas una vez leídas.

## 3. Calendarios

Cada fila de `CALENDAR` es un calendario con ID único `clndr_id`, nombre `clndr_name` y, si `base_clndr_id` apunta a
otro calendario existente, deriva de él. El contenido está en `clndr_data`, un **texto estructurado**.

### 3.1. El texto estructurado

Es una estructura de registros anidados con esta gramática:

```
registro := "(" número "||" nombre "(" atributos ")" "(" registro* ")" ")"
atributos := vacío | clave "|" valor ( "|" clave "|" valor )*
```

El número inicial no se usa. El nombre es el texto hasta el paréntesis de los atributos. Puede haber espacios, saltos
de línea y caracteres de control entre los elementos. Un lector tolerante devuelve lo que haya podido leer si el texto
está cortado, y limita la profundidad de anidamiento.

Ejemplo real (abreviado):

```
(0||CalendarData()(
   (0||DaysOfWeek()(
      (0||1()())
      (0||2()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))
      …
      (0||7()())))
   (0||Exceptions()(
      (0||0(d|43650)())
      (0||1(d|43651)())
      …))))
```

### 3.2. Contenido

- Registro **`DaysOfWeek`**: siete hijos de nombre `1` a `7`, **1 = domingo … 7 = sábado**. Cada hijo de un día es un
  tramo horario con atributos `s` (comienzo) y `f` (fin), en `hh:mm` (algunas versiones escriben `8:00 AM`). Un día
  sin tramos es no laborable. Un fin `00:00` es medianoche del final del día.
- Registro **`Exceptions`**: cada hijo es una excepción de **un día**, con atributo `d` = número de días desde el
  **30 de diciembre de 1899** (la fecha «de serie» de las hojas de cálculo: 43650 = 2019-07-04). Sus hijos son los
  tramos horarios de ese día; sin hijos, el día no se trabaja.
- Si ningún día de la semana tiene tramos (o falta `DaysOfWeek`), P6 aplica su calendario por defecto: lunes a viernes
  de 08:00 a 16:00.
- No hay excepciones periódicas ni semanas laborales con vigencia.

Los días de un calendario de P6 nunca son «heredados»: cada calendario define sus siete días. La herencia
(`base_clndr_id`) solo sirve para las excepciones.

**Calendario del proyecto**: `PROJECT.clndr_id`; si no existe, el calendario con `default_flag` = `Y`; si no, el
llamado «Standard»; si no, el primero.

## 4. EDT (tabla `PROJWBS`): tareas resumen

P6 separa la estructura (EDT) de las actividades. En el modelo de salida, **cada elemento de la EDT es una tarea
resumen** y las actividades cuelgan del suyo.

- ID único de la tarea = `wbs_id`; nombre = `wbs_name`; fecha límite = `anticip_end_date`.
- Jerarquía por `parent_wbs_id`; un elemento cuyo padre no pertenece al proyecto queda en la raíz. Orden entre
  hermanos: `seq_num`.
- Código EDT: `wbs_short_name` precedido por los de sus antepasados, unidos con el separador del proyecto
  (`PROJECT.name_sep_char`, por defecto punto).
- Notas: las filas de `WBSMEMO` de ese `wbs_id` (HTML; § 10), unidas con saltos de línea.

## 5. Actividades (tabla `TASK`)

| Columna | Uso |
|---|---|
| `task_id` | ID único (§ 5.1) |
| `wbs_id` | Elemento de la EDT del que cuelga |
| `task_code` | Código de la actividad (lo que el usuario llama «ID de actividad»): criterio de orden |
| `task_name` | Nombre |
| `task_type` | `TT_Task` dependiente de tarea, `TT_Rsrc` dependiente de recurso, `TT_Mile` hito de comienzo, `TT_FinMile` hito de fin, `TT_LOE` nivel de esfuerzo, `TT_WBS` resumen de EDT |
| `status_code` | `TK_NotStart`, `TK_Active`, `TK_Complete` |
| `clndr_id` | Calendario de la actividad |
| `act_start_date`, `act_end_date` | Comienzo y fin reales |
| `early_start_date`, `early_end_date`, `late_start_date`, `late_end_date` | Fechas tempranas y tardías |
| `restart_date`, `reend_date` | Comienzo y fin de lo que **queda** por hacer |
| `target_start_date`, `target_end_date` | Comienzo y fin **planificados** |
| `expect_end_date` | Fin esperado |
| `target_drtn_hr_cnt`, `remain_drtn_hr_cnt` | Duración planificada y restante, en horas |
| `total_float_hr_cnt`, `free_float_hr_cnt` | Holgura total y libre, en horas |
| `act_work_qty`, `remain_work_qty`, `target_work_qty` | Trabajo (mano de obra) real, restante y planificado, en horas |
| `act_equip_qty`, `remain_equip_qty`, `target_equip_qty` | Lo mismo para equipos |
| `cstr_type`, `cstr_date` | Restricción principal |
| `priority_type` | Prioridad |

### 5.1. ID únicos que chocan

`wbs_id` y `task_id` salen de contadores distintos de P6 y pueden coincidir. Como en el modelo comparten espacio, si
el `task_id` de una actividad ya está usado por un elemento de la EDT, a la actividad se le asigna el menor entero
positivo libre, y las tablas que la citan (`TASKPRED`, `TASKRSRC`, `TASKMEMO`, `UDFVALUE`) deben traducirse.

### 5.2. Fechas

- **Comienzo** = el primero que exista de: comienzo real, comienzo de lo restante, comienzo planificado, comienzo
  temprano.
- **Fin** = el primero que exista de: fin real, fin de lo restante, fin planificado, fin temprano.
- Comienzo/fin reales, tempranos y tardíos: tal cual.

### 5.3. Duración

En horas. Se distinguen la parte real y la restante:

- **Duración real**: si hay comienzo real, el tiempo laborable (en el calendario de la actividad, o el del proyecto)
  entre el comienzo real y el fin real; si aún no hay fin real, hasta la fecha de estado del proyecto (nunca
  negativa). Sin comienzo real: no hay.
- **Duración restante**: `remain_drtn_hr_cnt`.
- **Duración de la tarea**: si hay parte real y parte restante (ambas distintas de cero), el tiempo laborable entre el
  comienzo y el fin de § 5.2; si solo hay parte real, esa; si no, la restante.

### 5.4. Avance

- **% completado** (por duración): con *P* = duración planificada y *R* = restante: si *P* = 0, es 100 cuando *R* = 0
  y el estado es `TK_Complete`, y 0 en otro caso; si *R* < *P*, (*P* − *R*) × 100 / *P*; si no, 0.
- **% de trabajo completado** (por unidades): con *A* = trabajo real (mano de obra + equipos) y *Q* = restante: si
  *A* = 0, es 0; si no, *A* × 100 / (*A* + *Q*).
- **Trabajo** = real + restante (mano de obra y equipos).

### 5.5. Restricción, prioridad, hito

| `cstr_type` | Restricción |
|---|---|
| `CS_MSO`, `CS_MANDSTART` | Debe comenzar el |
| `CS_MSOA` | No comenzar antes del |
| `CS_MSOB` | No comenzar después del |
| `CS_MEO`, `CS_MANDFIN` | Debe finalizar el |
| `CS_MEOA` | No finalizar antes del |
| `CS_MEOB` | No finalizar después del |
| `CS_ALAP` | Lo más tarde posible |
| otro o vacío | Lo antes posible |

`priority_type`: `PT_Top` → 900, `PT_High` → 600, `PT_Normal` (u otro) → 500, `PT_Low` → 400, `PT_Lowest` → 100.

Hito: `task_type` = `TT_Mile` o `TT_FinMile`.

### 5.6. Línea base

P6 guarda en la propia actividad sus valores planificados; forman la **línea base 0** de la tarea: comienzo y fin
planificados, duración planificada (horas), trabajo planificado (mano de obra + equipos). Solo se genera si el
proyecto no remite a otro proyecto de línea base (`PROJECT.sum_base_proj_id` vacío).

## 6. Orden, ID y niveles

El orden de las tareas es el del árbol de la EDT recorrido en profundidad. En cada nivel van **primero las
actividades**, ordenadas por `task_code` (comparación de texto; las que no tienen código, al final), y **después los
elementos hijos de la EDT**, en su orden (`seq_num`).

Recorriendo ese orden: el ID es 1, 2, 3…; el nivel de esquema es la profundidad (1 para la raíz); la madre es el
elemento de la EDT que contiene a la tarea (las de la raíz no tienen madre); el número de esquema es la posición
entre hermanas, encadenada (`1.2.3`). Una actividad toma como código EDT el de su elemento de la EDT. Es resumen todo
elemento de la EDT (tenga o no hijos).

Si el proyecto tiene un único elemento raíz en la EDT, el título del proyecto es el nombre de ese elemento.

## 7. Relaciones (tabla `TASKPRED`)

`task_id` es la sucesora y `pred_task_id` la predecesora. `pred_type`: `PR_FS` fin-comienzo, `PR_SS`
comienzo-comienzo, `PR_FF` fin-fin, `PR_SF` comienzo-fin (cualquier otro valor: fin-comienzo). `lag_hr_cnt` es la
posposición en horas. Se descartan las relaciones con alguna de las dos actividades fuera del proyecto leído.

## 8. Holguras y crítica

**Holgura total** de una actividad: `total_float_hr_cnt`, en horas. Si viene vacía:

- actividad con fin real: 0;
- en otro caso se calculan, en horas laborables de su calendario, la **holgura de comienzo** (del comienzo temprano
  al comienzo tardío) y la **holgura de fin** (del fin temprano al fin tardío). Según `SCHEDOPTIONS.sched_float_type`:
  `FT_SS` → la de comienzo; `FT_FF` → la de fin; otro valor (`FT_Smallest`) → la de fin si la actividad ya tiene
  comienzo real, y si no la menor de las dos (requiere que la actividad tenga duración).

**Holgura libre**: `free_float_hr_cnt`. Si viene vacía:

- 0 si la actividad tiene fin real, fin esperado, es de nivel de esfuerzo (`TT_LOE`) o tiene restricción `CS_MANDFIN`;
- si no, se calcula con sus sucesoras (ignorando las de nivel de esfuerzo). Para cada relación se toma una fecha de la
  predecesora y otra de la sucesora según el tipo —FC: fin → comienzo temprano de la sucesora; CC: comienzo → comienzo
  temprano; FF: fin → fin temprano; CF: comienzo → fin temprano—, donde el comienzo y fin de la predecesora son los
  tempranos si no ha empezado y los «de lo restante» si ya empezó. El margen de esa relación es el tiempo laborable
  entre ambas fechas menos la posposición (en una relación CC de una actividad empezada, la posposición se reduce en
  la duración real ya transcurrida, sin bajar de 0); si falta alguna fecha, 0. La holgura libre es el menor margen
  entre todas las sucesoras; si resulta negativa, 0. Se redondea al minuto;
- sin sucesoras: 0 si la restricción es `CS_MANDSTART` o `CS_MANDFIN`; si no, el tiempo laborable entre el fin
  temprano de la actividad y el fin programado del proyecto (`scd_end_date`).

**Crítica**. P6 define el camino crítico de dos maneras (`PROJECT.critical_path_type`):

- `CT_TotFloat` (por holgura total): una actividad es crítica si no tiene fin real, su % completado no es 100 y su
  holgura total es ≤ `critical_drtn_hr_cnt` (horas; se usa su parte entera);
- `CT_DrivPath` (camino más largo): la marca depende de un cálculo de red que el archivo no trae; el lector actual
  deja todas las actividades como **no críticas** en este caso. (La columna `TASK.driving_path_flag` = `Y`, cuando
  existe, es la marca que P6 calculó: se recomienda usarla. **Sin verificar.**)

## 9. Elementos de la EDT como resúmenes: acumulados

Las tareas resumen (EDT) no traen fechas ni duración: se calculan de sus hijas (actividades y sub-elementos), de abajo
arriba:

| Dato del resumen | Regla |
|---|---|
| Comienzo, comienzo real, comienzo temprano, comienzo tardío, comienzo planificado, comienzo de lo restante | El menor de las hijas |
| Fin, fin temprano, fin tardío, fin planificado, fin de lo restante | El mayor de las hijas |
| Fin real | El mayor de las hijas, **solo si todas** tienen fin real |
| Trabajo, costo, costo real, costo fijo | Suma |
| Calendario | Si todas las hijas usan el mismo calendario y no es el del proyecto, ese; si no, el del proyecto |
| Crítica | Si alguna hija lo es |
| Duración | En horas laborables de su calendario: si no está terminado, (comienzo real → comienzo de lo restante) + (comienzo de lo restante → fin de lo restante); si está terminado, comienzo real → fin real. Donde falte el «restante» se usa el temprano y, si no, el planificado. Los tramos negativos se ignoran |
| % completado | (planificado − restante) / planificado × 100, con «planificado» = tiempo laborable entre su comienzo y fin planificados y «restante» el tramo restante anterior; acotado a 0–100 |
| Línea base 0 | Comienzo y fin planificados, su duración laborable, la suma del trabajo planificado y del costo planificado de las asignaciones |
| Holgura libre | 0 |
| Holgura total | Calculada de sus fechas tempranas y tardías como en § 8 |

## 10. Recursos, roles, asignaciones y notas

**Recursos** (`RSRC`): ID único `rsrc_id`; ID = orden de aparición (1, 2…); nombre `rsrc_name`; tipo material si
`rsrc_type` = `RT_Mat` (trabajo en los demás: `RT_Labor`, `RT_Equip`); correo `email_addr`; notas `rsrc_notes` (HTML);
calendario `clndr_id`. Se leen todos los del archivo, no solo los del proyecto.

**Tarifas** (`RSRCRATE`): cada fila vale desde su `start_date`. Tasa estándar = `cost_per_qty` (por hora); tasa de
horas extra = `cost_per_qty2`; capacidad máxima = `max_qty_per_hr` × 100. Se entrega la tarifa **vigente**: la de
fecha de comienzo más reciente que no sea posterior a hoy (si ninguna, la primera). Costo por uso: 0. (Como en MSPDI,
esto hace el resultado dependiente de la fecha del sistema; es admisible tomar siempre la última.)

**Roles** (`ROLES`): se añaden como recursos de trabajo después de los recursos, con ID único `role_id` (si choca con
el de un recurso, se omite), nombre `role_name`, notas `role_descr` y tarifas de `ROLERATE`.

**Asignaciones** (`TASKRSRC`): tarea `task_id` (solo actividades, no EDT); recurso `rsrc_id` o, si está vacío,
`role_id`; se descartan las de recurso inexistente.

| Dato | Regla |
|---|---|
| Unidades | `target_qty_per_hr` × 100 |
| Trabajo real | `act_reg_qty` + `act_ot_qty` (horas) |
| Trabajo | Trabajo real + `remain_qty` |
| Costo real | `act_reg_cost` + `act_ot_cost` |
| Costo | Costo real + `remain_cost` |
| Comienzo | El primero que exista de `act_start_date`, `restart_date`, `target_start_date` |
| Fin | El primero que exista de `act_end_date`, `reend_date`, `target_end_date` |

Los costos **no** van multiplicados por 100. El costo y el costo real de cada actividad son la suma de los de sus
asignaciones (P6 no los guarda en la actividad).

**Notas** (`TASKMEMO`, `WBSMEMO`, `rsrc_notes`): son HTML. Para el texto plano se quitan las etiquetas (todo lo que va
entre `<` y `>`), se traducen las entidades (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&nbsp;`, numéricas) y el carácter 127
se convierte en salto de línea. Varias notas de una misma actividad se unen con saltos de línea.

## 11. Campos definidos por el usuario

`UDFTYPE` define cada campo: `udf_type_id`, `table_name` (`TASK`, `PROJWBS`, `RSRC`, `TASKRSRC`), `udf_type_name`
(nombre interno), `udf_type_label` (rótulo que ve el usuario) y `logical_data_type`. `UDFVALUE` da los valores:
`udf_type_id`, `fk_id` (el ID de la fila a la que pertenece, en su tabla), y el valor en `udf_text`, `udf_number` o
`udf_date` según el tipo:

| `logical_data_type` | Columna | Tipo en el modelo |
|---|---|---|
| `FT_TEXT` (y cualquier otro) | `udf_text` | Texto |
| `FT_START_DATE`, `FT_END_DATE` | `udf_date` | Fecha |
| `FT_INT`, `FT_FLOAT_2_DECIMALS`, `FT_STATICTYPE` | `udf_number` | Número |
| `FT_MONEY` | `udf_number` | Costo |

En el modelo: campo personalizado con nombre = `udf_type_name`, y su alias = `udf_type_label` (entidad «tarea» para
`TASK` y `PROJWBS`, «recurso» para `RSRC`, «asignacion» para `TASKRSRC`).
