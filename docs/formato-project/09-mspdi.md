# 09. MSPDI: el XML de Project

MSPDI («Microsoft Project Data Interchange») es el formato que produce Project con «Guardar como → XML». Microsoft
publica su esquema (`mspdi_pj12.xsd` y versiones posteriores); este documento resume lo que un lector necesita y las
conversiones de unidades, y señala lo que los archivos reales hacen distinto del esquema.

## 1. Forma general

- Documento XML con raíz **`Project`** en el espacio de nombres `http://schemas.microsoft.com/project`. Algunos
  programas escriben la raíz con prefijo o sin espacio de nombres: conviene comparar los nombres de elemento sin
  prefijo y sin exigir el espacio de nombres.
- Codificación: la que declare el XML (casi siempre UTF-8); puede traer marca BOM (UTF-8 o UTF-16). Si no declara nada
  y no es UTF-8 válido, se interpreta como Windows-1252.
- Todo son **elementos** (no hay atributos con datos). Los valores son texto: enteros, reales con punto decimal,
  booleanos `0`/`1` (hay que aceptar también `true`/`false`), fechas y duraciones.
- Por seguridad, el lector **no debe procesar DTD ni entidades externas**; solo las cinco entidades predefinidas y las
  referencias numéricas de carácter.
- El orden de los elementos dentro de su padre no debe importar. Los elementos desconocidos se ignoran.

Estructura:

```
Project
├── (propiedades sueltas: Title, Author, StartDate, MinutesPerDay, CalendarUID…)
├── OutlineCodes / OutlineCode …            definiciones de códigos de esquema y listas de valores
├── ExtendedAttributes / ExtendedAttribute … definiciones de campos personalizados (alias)
├── Calendars / Calendar …
├── Tasks / Task …
├── Resources / Resource …
└── Assignments / Assignment …
```

## 2. Tipos de valor

| Tipo | Formato | Notas |
|---|---|---|
| Fecha y hora | `AAAA-MM-DDThh:mm:ss` | Sin zona (hora local del proyecto). Hay que tolerar fracción de segundos, sufijo de zona (se ignora), segundos ausentes y solo fecha. Los segundos se descartan |
| Hora | `hh:mm:ss` | En calendarios. `00:00:00` como **fin** de un tramo significa medianoche del final del día (24:00) |
| Duración | Duración XSD: `PT8H0M0S` | Project escribe siempre horas, minutos y segundos (`PT40H0M0S` = 40 h = 5 días de 8 h). Hay que aceptar la forma general `PnYnMnDTnHnMnS` y el signo `-` inicial |
| Importe | Real | Los **costos** van multiplicados por 100: `Cost` 400000 = 4000,00. Las **tasas** van tal cual, por hora |
| Unidades | Real | 1 = 100 %: `MaxUnits` 1.00 y `Units` 0.5 significan 100 % y 50 % |
| Holguras, posposición | Entero | **Décimas de minuto** de tiempo laborable: 4800 = 1 día de 8 h |
| Booleano | `0` / `1` | |

### 2.1. Duraciones

El valor XSD da la cantidad en tiempo laborable; la unidad en que debe **presentarse** la da un código de formato
aparte (`DurationFormat` y similares):

| Código | Unidad | Código | Unidad |
|---:|---|---:|---|
| 3 | minutos | 4 | minutos transcurridos |
| 5 | horas | 6 | horas transcurridas |
| 7 | días | 8 | días transcurridos |
| 9 | semanas | 10 | semanas transcurridas |
| 11 | meses | 12 | meses transcurridos |
| 19 | porcentaje | 20 | porcentaje transcurrido |
| 21 | ninguno (usar el formato por defecto del proyecto) | 53 | días, estimada |
| 35–44 | los mismos que 3–12, **estimada** (la duración lleva «?») | 51, 52 | porcentaje y porcentaje transcurrido, estimada |

Cualquier otro código: el formato por defecto del proyecto (`Project/DurationFormat`); si tampoco lo hay, horas.

Conversión: se pasa la duración XSD a horas (o a la mayor unidad que traiga: si trae días, 1 día XSD = 24 h; meses =
30 días; años = 365 días —Project no los usa, pero otros programas sí—) y de ahí a la unidad de presentación con las
equivalencias del documento 08, § 1, usando `MinutesPerDay`, `MinutesPerWeek` y `DaysPerMonth` del propio archivo. Las
unidades transcurridas usan 24 h por día.

Ejemplo: `Duration` = `PT16H0M0S`, `DurationFormat` = 7, `MinutesPerDay` = 480 → 2 días.

## 3. Propiedades del proyecto (hijos directos de `Project`)

| Elemento | Significado |
|---|---|
| `SaveVersion` | Versión de Project que escribió el archivo (9, 10, 11, 12, 14…) |
| `Title`, `Subject`, `Author`, `Company`, `Manager`, `Category` | Resumen del documento |
| `CreationDate`, `LastSaved` | Fechas de creación y de último guardado |
| `StartDate`, `FinishDate` | Comienzo y fin del proyecto |
| `StatusDate` | Fecha de estado (ausente si no se fijó) |
| `ScheduleFromStart` | 1 = programado desde el comienzo |
| `CalendarUID` | ID único del calendario del proyecto |
| `MinutesPerDay`, `MinutesPerWeek`, `DaysPerMonth` | Parámetros de conversión (480, 2400, 20 si faltan) |
| `DurationFormat` | Formato de duración por defecto (códigos de § 2.1) |
| `CurrencySymbol`, `CurrencyCode`, `CurrencyDigits`, `CurrencySymbolPosition` | Moneda |
| `CriticalSlackLimit` | Límite de holgura para crítica, en días |
| `DefaultStartTime`, `DefaultFinishTime` | Horas por defecto |
| `WeekStartDay` | 0 = domingo … 6 = sábado |

Los comentarios del proyecto no tienen elemento propio: son las notas (`Notes`) de la tarea de ID único 0.

## 4. Calendarios

`Calendars/Calendar`:

| Elemento | Significado |
|---|---|
| `UID` | ID único |
| `Name` | Nombre (puede faltar en calendarios de recurso) |
| `IsBaseCalendar` | 1 = calendario base |
| `BaseCalendarUID` | ID único del calendario base del que deriva; −1 o ausente si es base |
| `WeekDays/WeekDay` | Días de la semana tipo y, en archivos antiguos, excepciones |
| `Exceptions/Exception` | Excepciones (Project 2007 en adelante) |
| `WorkWeeks/WorkWeek` | Semanas laborales con vigencia (Project 2007 en adelante) |

`WeekDay`:

| Elemento | Significado |
|---|---|
| `DayType` | 1 = domingo, 2 = lunes, … 7 = sábado; **0 = excepción** (formato antiguo) |
| `DayWorking` | 1 = laborable, 0 = no laborable |
| `TimePeriod/FromDate`, `TimePeriod/ToDate` | Solo con `DayType` 0: tramo de fechas de la excepción |
| `WorkingTimes/WorkingTime/FromTime`, `…/ToTime` | Tramos horarios |

Un día de la semana que **no aparece** en `WeekDays` es «heredado» (en un calendario derivado) o toma el valor por
defecto. Un día con `DayWorking` 1 sin `WorkingTimes` usa 08:00–12:00 y 13:00–17:00.

**Excepciones, dos formas.** Project 2003 y anteriores escriben las excepciones como `WeekDay` con `DayType` 0. Project
2007 y posteriores escriben **las dos cosas**: los `WeekDay` de tipo 0 (por compatibilidad) y el bloque `Exceptions`.
Regla: si el calendario tiene bloque `Exceptions`, se usa ese y se ignoran los `WeekDay` de tipo 0; si no, se usan
estos.

`Exception`:

| Elemento | Significado |
|---|---|
| `TimePeriod/FromDate`, `TimePeriod/ToDate` | Primera y última fecha (la hora no cuenta; `ToDate` suele traer 23:59) |
| `Name` | Nombre |
| `EnteredByOccurrences`, `Occurrences` | Si se definió por número de repeticiones, y cuántas |
| `Type` | Periodicidad: 1 diaria; 7 diaria cada *N* días; 6 semanal; 4 mensual por día del mes; 5 mensual relativa; 2 anual por fecha; 3 anual relativa. Ausente o 0: no periódica |
| `Period` | Cada cuántos días/semanas/meses (1 si falta) |
| `DaysOfWeek` | Semanal: bits de los días (domingo 1, lunes 2, martes 4, miércoles 8, jueves 16, viernes 32, sábado 64) |
| `MonthDay` | Día del mes (mensual por día y anual por fecha) |
| `MonthItem` | Día de la semana + 2 en las relativas (3 = domingo … 9 = sábado) |
| `MonthPosition` | Posición en las relativas: 0 primero … 3 cuarto, 4 último |
| `Month` | Mes − 1 en las anuales (0 = enero) |
| `DayWorking`, `WorkingTimes` | Si esas fechas se trabajan y en qué horas |

Los códigos son los mismos que en el `.mpp`; el despliegue en fechas sigue las reglas del documento 05, § 6. Una
excepción de tipo 1 (o 7 con período 1) es un tramo continuo de `FromDate` a `ToDate`. Una excepción sin fechas se
descarta; si solo trae una de las dos, vale para ese único día.

Verificación: `generated/calendar-recurring-exceptions/*-mspdi.xml` (27 excepciones cada uno), que además coinciden
con sus gemelos `.mpp`. Ejemplo literal: «Weekly 2 Tuesday»: `FromDate` 2001-01-01, `ToDate` 2001-02-13, `Occurrences`
4, `Type` 6, `Period` 2, `DaysOfWeek` 4, `DayWorking` 0 → no laborables los martes 2001-01-02, 01-16, 01-30 y 02-13.

`WorkWeek`: `TimePeriod` (`FromDate`, `ToDate`), `Name` y un `WeekDays` con la misma forma que el de la semana tipo.
El lector actual **no** las lee; el nuevo debe leerlas (el modelo de salida las admite).

Otras reglas:

- `BaseCalendarUID` que apunta a un calendario inexistente o a sí mismo: se trata como calendario base. Los ciclos de
  herencia se rompen.
- El calendario del proyecto es `Project/CalendarUID`; si no existe ese calendario, el primero del archivo.
- Un calendario derivado sin nombre toma el del recurso que lo usa.
- Los calendarios derivados que no usa ningún recurso ni tarea, ni sirven de base a otro, no se entregan.

## 5. Tareas

`Tasks/Task`. Elementos que usa el producto:

| Elemento | Significado y conversión |
|---|---|
| `UID` | ID único |
| `ID` | ID (ver § 5.1) |
| `Name` | Nombre |
| `IsNull` | 1 = tarea nula (fila en blanco): solo valen `UID` e `ID` |
| `WBS`, `OutlineNumber`, `OutlineLevel` | EDT, número de esquema, nivel |
| `Start`, `Finish` | Comienzo y fin |
| `Duration`, `DurationFormat` | Duración y su unidad de presentación (§ 2.1) |
| `Work` | Trabajo (duración XSD; se presenta en la unidad de `DurationFormat`) |
| `ActualStart`, `ActualFinish` | Comienzo y fin reales |
| `EarlyStart`, `EarlyFinish`, `LateStart`, `LateFinish` | Fechas tempranas y tardías |
| `PercentComplete`, `PercentWorkComplete` | 0–100 |
| `Milestone`, `Summary`, `Critical` | Booleanos. `Critical` se toma tal cual |
| `Active` | Booleano; **si falta, la tarea es activa** (el elemento existe desde Project 2010) |
| `Manual` | Booleano; programada manualmente (desde Project 2010) |
| `TotalSlack`, `FreeSlack` | Décimas de minuto → minutos = valor / 10 |
| `Cost`, `ActualCost`, `FixedCost` | Valor / 100 |
| `ConstraintType` | 0–7, códigos del documento 03, § 6 |
| `ConstraintDate`, `Deadline` | Fechas |
| `Priority` | 0–1000 |
| `CalendarUID` | Calendario de la tarea; −1 o inexistente = ninguno |
| `Notes` | Texto plano |
| `Hyperlink`, `HyperlinkAddress` | Texto a mostrar y dirección del hipervínculo |
| `PredecessorLink` | Vínculos (§ 5.2); se repite |
| `Baseline` | Líneas base (§ 5.3); se repite |
| `ExtendedAttribute` | Valores de campos personalizados (§ 7); se repite |
| `OutlineCode` | Valores de códigos de esquema (§ 7); se repite |

Reglas:

- Un hito sin `Finish` toma como fin su comienzo.
- La jerarquía no viene escrita: se arma con `OutlineLevel` en orden de ID (documento 08, § 5). La marca de resumen
  se recalcula (tiene subtareas), y la tarea de ID único 0 es siempre resumen.
- Si falta `WBS`, se genera (documento 08, § 5.4). `OutlineNumber` se toma del archivo.

### 5.1. ID que faltan o se repiten

Los archivos generados por otros programas a veces no traen `ID`, o los traen repetidos o desordenados. Regla: se
recorren las tareas en el orden del archivo con un contador que empieza en 0 si el menor ID (o, si ningún `Task` trae
`ID`, el menor `UID`) es 0, y en 1 si no. Si el `ID` de la tarea es mayor o igual que el contador, se respeta y el
contador pasa a ID + 1; si falta o es menor, la tarea recibe el valor del contador, que se incrementa. Al final las
tareas se ordenan por ID.

### 5.2. Vínculos (`PredecessorLink`)

| Elemento | Significado |
|---|---|
| `PredecessorUID` | ID único de la predecesora (la sucesora es la tarea que contiene el elemento) |
| `Type` | 0 FF, 1 FC, 2 CF, 3 CC. Si falta: FC |
| `LinkLag` | Posposición en **décimas de minuto** (negativa = adelanto). Con formato de porcentaje, el porcentaje tal cual |
| `LagFormat` | Unidad de presentación de la posposición (códigos de § 2.1) |
| `CrossProject` | 1 = la predecesora está en otro proyecto: el vínculo se descarta |

La posposición se entrega en la unidad de `LagFormat`: (valor / 10) minutos convertidos a esa unidad. Se descartan los
vínculos cuya predecesora no existe en el archivo.

Verificación (`generated/task-links/task-links-project2010-mspdi.xml`): `LinkLag` 4800 con `LagFormat` 7 = 1 día;
9600 = 2 días; `LagFormat` 9 = semanas.

### 5.3. Líneas base (`Baseline`)

`Number` (0 a 10), `Start`, `Finish`, `Duration` (se presenta en la unidad de la duración de la tarea), `Work`
(en horas), `Cost` (/ 100). Si un número se repite, vale el último.

## 6. Recursos y asignaciones

`Resources/Resource`:

| Elemento | Significado y conversión |
|---|---|
| `UID`, `ID`, `Name` | |
| `Type` | **0 = material, 1 = trabajo, 2 = costo** |
| `IsCostResource` | 1 = recurso de costo (Project 2007 lo escribe con `Type` 0) |
| `Initials`, `Group`, `EmailAddress`, `MaterialLabel` | Textos |
| `MaxUnits` | × 100 → porcentaje |
| `StandardRate`, `OvertimeRate` | Tasa **por hora**, sin escalar. `StandardRateFormat`/`OvertimeRateFormat` (1 minuto, 2 hora, 3 día, 4 semana, 5 mes, 7 año, 8 material) solo indican cómo se muestra |
| `CostPerUse`, `Cost` | / 100 |
| `Work` | Duración XSD → horas (o la unidad por defecto del proyecto) |
| `CalendarUID` | Calendario del recurso |
| `Notes` | Texto |
| `Rates/Rate` | Tablas de tasas con vigencia: `RateTable` (0 = A … 4 = E), `RatesFrom`, `RatesTo`, `StandardRate`, `OvertimeRate`, `CostPerUse` |
| `AvailabilityPeriods/AvailabilityPeriod` | `AvailableFrom`, `AvailableTo`, `AvailableUnits` |

Tasas y capacidad: los elementos `StandardRate`, `OvertimeRate`, `CostPerUse` y `MaxUnits` del recurso son los valores
vigentes cuando se guardó el archivo, y son los que debe entregar el lector. (El lector actual, siguiendo a la
implementación de referencia, elige en la tabla A de `Rates` y en `AvailabilityPeriods` el tramo que contiene **la
fecha de hoy**, con lo que el resultado depende del día en que se abre el archivo; no se recomienda. Si se quiere
conservar ese comportamiento: fechas ausentes o fuera del intervalo 1984-01-01 a 2049-12-31 equivalen a «sin límite», y
un `RatesTo` cuya hora acaba en minuto múltiplo de 5 se entiende un minuto antes.)

Verificación (`mspdiresource.xml`): recurso 1 «Wade Golden», `Type` 1, `StandardRate` 50, `OvertimeRate` 100,
`MaxUnits` 1.00, `Work` PT80H0M0S, `Cost` 400000 → 50/h, 100/h, 100 %, 80 h, 4000. En
`generated/resource-misc/*-mspdi.xml`: `CostPerUse` 123 → 1,23.

`Assignments/Assignment`:

| Elemento | Significado y conversión |
|---|---|
| `UID` | ID único |
| `TaskUID`, `ResourceUID` | Tarea y recurso. `ResourceUID` −65535 (o un recurso inexistente) = sin recurso |
| `Units` | × 100 → porcentaje |
| `Work`, `ActualWork` | Duración XSD → horas |
| `Cost` | / 100 |
| `Start`, `Finish` | Fechas |

Se descartan las asignaciones cuya tarea no existe.

## 7. Campos personalizados y códigos de esquema

**Definiciones.** `Project/ExtendedAttributes/ExtendedAttribute`: `FieldID` (identificador completo en decimal:
188743731 = `0x0B400033` = Text1 de tarea; ver anexo A), `FieldName` (nombre interno, p. ej. «Text1»), `Alias` (el
nombre que le dio el usuario) y, a veces, `Ltuid` (GUID de su lista de valores). `Project/OutlineCodes/OutlineCode`:
`FieldID` (o, en su lugar, `Guid`, que se resuelve contra el `Ltuid` de una definición), `Alias` y `Values/Value` con
`ValueID`, `ParentValueID` y `Value`.

Alias de un campo: el de su `ExtendedAttribute`; si no tiene, el de su `OutlineCode`.

**Valores.** En cada tarea o recurso:

- `ExtendedAttribute`: `FieldID`, `Value` y, para duraciones, `DurationFormat`. Si en lugar de `Value` trae `ValueID`
  (o `ValueGUID`), el valor está en la lista de valores del campo.
- `OutlineCode`: `FieldID` y `ValueID`: el texto es el del valor de lista con ese `ValueID`, precedido por los de sus
  padres (`ParentValueID`) unidos con punto; la cadena de padres se corta en un padre inexistente (el 0 de la raíz).

Interpretación de `Value` según la familia del campo: Texto y Código de esquema, tal cual; Número, real (hay archivos
con coma decimal: aceptarla); Costo, real / 100; Marca, `1` = sí; Fecha/Comienzo/Fin, fecha y hora; Duración, duración
XSD en la unidad de su `DurationFormat` (o la del proyecto).

Los `FieldID` con el bit `0x8000` en los 16 bits bajos son campos personalizados de empresa; su alias, si no hay
`Alias`, es `FieldName`.

## 8. Resumen de diferencias entre el esquema y los archivos reales

| El esquema dice… | Los archivos hacen… |
|---|---|
| `ID` es obligatorio y único | Falta o se repite en archivos de terceros (§ 5.1) |
| Las excepciones van en `Exceptions` | Project 2003 las escribe como `WeekDay` de tipo 0; 2007+ escribe ambas (§ 4) |
| `Type` del recurso distingue costo | Project 2007 usa `Type` 0 + `IsCostResource` 1 |
| `Active` existe | No existe antes de Project 2010: ausente = activa |
| Fechas `xsd:dateTime` | Algunos generadores añaden zona o milisegundos, u omiten la hora |
| Reales con punto | Algunos generadores escriben coma decimal en `Value` |
| `BaseCalendarUID` válido | Puede apuntar a un calendario que no existe |
