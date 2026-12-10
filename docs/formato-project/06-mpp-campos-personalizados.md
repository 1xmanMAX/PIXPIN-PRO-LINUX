# 06. `.mpp` (MPP9/12/14): campos personalizados, alias, códigos de esquema y listas de valores

Project ofrece a cada tarea, recurso y asignación un juego fijo de campos libres:

| Familia | Cantidad | Tipo de valor |
|---|---:|---|
| Texto (Text) | 30 | texto |
| Número (Number) | 20 | número real |
| Fecha (Date) | 10 | fecha y hora |
| Comienzo (Start), Fin (Finish) | 10 + 10 | fecha y hora |
| Costo (Cost) | 10 | importe |
| Duración (Duration) | 10 | duración (con su campo de unidad) |
| Marca (Flag) | 20 | sí/no |
| Código de esquema (Outline Code) | 10 | texto jerárquico (`A.B.C`), normalmente elegido de una lista |

El usuario puede darles un **alias** («Text1» → «Partida») y, desde Project 2002, asociarles una **lista de valores**.
El producto necesita: el valor de cada campo en cada tarea y recurso, y los alias.

Los ID de estos campos están en el anexo A (por ejemplo, tareas: Text1 = 51, Text2 = 54, Text3 = 57, Number1 = 87,
Flag1 = 72, Cost1 = 106, Date1 = 265, Text11 = 317, Outline Code1 = 416…; son los mismos que MSPDI escribe en
`FieldID`, sumado el prefijo). Su ubicación la da el mapa de campos como para cualquier otro campo; casi siempre están
en datos variables.

## 1. Lectura de los valores

| Familia | Cómo se lee | Cuándo se considera «sin valor» |
|---|---|---|
| Texto | Tipo «texto» (documento 03, § 2), o referencia a lista (§ 3) | Cadena vacía |
| Número | `f64`, o referencia a lista | 0 |
| Costo | Tipo «moneda» (`f64` / 100) | 0 |
| Fecha, Comienzo, Fin | Fecha y hora de 4 bytes, o referencia a lista | Fecha vacía |
| Duración | `i32` en décimas de minuto con la unidad de su campo «Duration*n* Units»; si no hay unidad, horas | 0 |
| Marca | Bits del elemento meta (documento 04, § 3 y § 5), **no** por el mapa | Bit apagado |
| Código de esquema | Ver § 4 | Cadena vacía |

Los campos sin valor no se incluyen en el modelo de salida. Una misma tarea no debe traer dos veces el mismo campo.

Verificación: Text1–Text10 y Number1–Number5 de 8577 tareas coinciden con la referencia (que solo vuelca esos); los
demás (Text11…30, Number6…20) se leen igual y dan valores coherentes en `generated/task-text` y
`generated/task-numbers` (la tarea *n* tiene Text*n* = «*n*» y Number*n* = *n*).

## 2. Alias

### 2.1. MPP12 y MPP14

Cada tabla tiene su propio «Props» («TBkndTask»/«Props», «TBkndRsc»/«Props», «TBkndAssn»/«Props»; los dos primeros
pueden estar cifrados). En él, la clave **71303169** contiene:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Tamaño de la tabla de índices |
| 4 | 4 | El mismo valor |
| 8 | 4 | Número de elementos *n* |
| 12 | 8 × *n* | Pares (identificador completo del campo `u32`, offset `u32` del alias dentro de este bloque) |
| … | … | Los alias |

En el offset indicado hay 4 bytes de cabecera y, a continuación (offset + 4), el alias en UTF-16LE terminado en nulo.
Un alias vacío equivale a «sin alias». Si un campo aparece dos veces, vale el último.

Verificación: `assignment/assignment-deletion/sf248.mpp`, tareas: 9 elementos; `0x0B400147` (Text21) → «PTC.RISK_DESC», `0x0B400148`
(Text22) → «PTC.RISK», `0x0B400149` (Text23) → «PTC.STATUS_DESC»…; recursos: `0x0C4000F4` (Text30) → «PTC.ID».

### 2.2. MPP9

En el «Props» del **proyecto**, la clave **1048577** (tareas) y la **1048578** (recursos) contienen una sucesión de
cadenas UTF-16LE terminadas en nulo, una por campo, en un orden fijo. La cadena de índice *k* (empezando en 0) es el
alias del campo según estas tablas; una cadena vacía significa «sin alias». Las cadenas de índices que no figuran en la
tabla se ignoran (más allá de las últimas hay bytes que no son texto).

Tareas (clave 1048577):

| Índices | Campos |
|---|---|
| 118–127 | Text1 … Text10 |
| 128–147 | Start1, Finish1, Start2, Finish2, … Start10, Finish10 (alternados) |
| 149–158 | Number1 … Number10 |
| 159, 161, 163, … 177 | Duration1 … Duration10 (de dos en dos) |
| 184–193 | Date1 … Date10 |
| 194–213 | Text11 … Text30 |
| 214–223 | Number11 … Number20 |
| 227–236 | Outline Code1 … Outline Code10 |
| 237–256 | Flag1 … Flag20 |
| 278–287 | Cost1 … Cost10 |

Recursos (clave 1048578):

| Índices | Campos |
|---|---|
| 52–81 | Text1 … Text30 |
| 82–91 | Start1 … Start10 |
| 92–101 | Finish1 … Finish10 |
| 102–121 | Number1 … Number20 |
| 122–131 | Duration1 … Duration10 |
| 145–154 | Date1 … Date10 |
| 155–164 | Outline Code1 … Outline Code10 |
| 165 | Flag10 |
| 166–174 | Flag1 … Flag9 |
| 175–184 | Flag11 … Flag20 |
| 207–216 | Cost1 … Cost10 |

Verificación: `legacy/alias.mpp` (un archivo donde cada campo tiene por alias su propio nombre más una letra): en el
índice 118 está «Text1t», en el 128 «Start1t», en el 129 «Finish1t», en el 149 «Number1t»; en recursos, 52 «Text1r»,
82 «Start1r». Los tramos de Duration, Date, Outline Code, Flag y Cost de la tabla no se comprobaron uno por uno.

## 3. Listas de valores («TBkndOutlCode»)

La carpeta «TBkndOutlCode» guarda todos los valores de todas las listas (las de los códigos de esquema y las de los
campos personalizados con lista). Cada **valor de lista** tiene un ID único, un valor, y opcionalmente un valor padre
(para los códigos de esquema jerárquicos).

Flujos: «FixedMeta» y «Fixed2Meta» (10 bytes por elemento), «FixedData», «Fixed2Data» (MPP12/14), «VarMeta»,
«Var2Data». Los tres primeros elementos son cabeceras (bit `0x04`) y el cuarto es un registro raíz sin valor.

Registro de «FixedData» (14 bytes observados):

| Offset | Tamaño | MPP12, MPP14/2010 (y MPP9) | MPP14/2013+ |
|---:|---:|---|---|
| 0 | 4 | Número de orden | igual |
| 4 | 2 | **ID único del valor** | igual |
| 8 | 2 | **ID único del valor padre** (0 = sin padre) | Nivel |
| 10 | 2 | — | **ID único del valor padre** |
| 12 | 2 | Nivel (1, 2…) | — |

Registro de «Fixed2Data» (34 bytes observados), en el mismo índice:

| Dato | MPP12, MPP14/2010 | MPP14/2013+ |
|---|---|---|
| GUID del valor (16 bytes) | offset 0 | offset 0 |
| GUID de la lista a la que pertenece | offset 16 | offset 18 |
| **Tipo del valor** (`u16`) | offset 32 | offset 16 |

Datos variables del valor (por su ID único):

| Clave | Contenido |
|---:|---|
| 22 | **El valor** (en MPP9, la clave es 1) |
| 23 | Un `f64` de ordenación (no se necesita) |

El valor se interpreta según el tipo:

| Tipo | Valor |
|---:|---|
| 4, 27 | Fecha y hora de 4 bytes |
| 6 | Duración: `i32` en décimas de minuto en el offset 0 y código de unidad (`u16`) en el offset 4 |
| 9 | Costo: `f64` / 100 |
| 15 | Número: `f64` |
| 21 y cualquier otro | Texto UTF-16LE |

En MPP9 no hay «Fixed2Data»: todos los valores son texto.

Un valor solo cuenta si su ID único aparece en «VarMeta» y tiene dato con clave 22.

Verificación: `generated/task-outlinecodes/task-outlinecodes-project2010-mpp14.mpp`: valor 1 = «OC1A» (padre 0, nivel
1), valor 2 = «OC1B» (padre 1, nivel 2), valor 3 = «OC2A»; tipo 21 en el offset 32. En el gemelo de Project 2013 los
mismos valores con el nivel en el offset 8, el padre en el 10 y el tipo 21 en el offset 16 de «Fixed2Data».

### 3.1. Referencia a un valor de lista dentro de un campo

Cuando un campo personalizado de texto, número o fecha (en datos variables) toma su valor de una lista, el bloque del
campo no contiene el valor sino una **referencia**. Se reconoce porque sus dos primeros bytes, como `u16`, valen
**`0x0701`** o **`0x0401`**:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | `0x0701` o `0x0401` |
| 2 | 4 | ID único del valor de lista (`i32`; −1 = buscar por GUID) |
| 6 | 16 | GUID del valor de lista |

El valor del campo es el del valor de lista con ese ID único; si no existe (o es −1), el del valor con ese GUID. Si el
tipo del valor de lista no cuadra con el del campo (por ejemplo un texto en un campo numérico), el campo queda sin
valor.

Caso particular: un bloque de exactamente **4 bytes** con esa marca en un campo de fecha contiene en el offset 2 una
fecha de 2 bytes (solo fecha), sin lista.

## 4. Códigos de esquema de la tarea o recurso

Cada «Outline Code*n*» tiene un campo acompañante «Outline Code*n* Index» (tareas: ID 417, 419, 421, … 435; el anexo A
los lista), que es el que realmente se guarda.

**MPP12 y MPP14.** El campo índice está en datos variables. Su bloque empieza con un `u16` de marca y un `i32` con un
ID único de valor de lista en el offset 2 (y el GUID en el 6, como en § 3.1).

- Si el byte alto de la marca es `0x07` (marca `0x07xx`): el código es **jerárquico**. Su texto es el del valor de
  lista indicado, precedido por los de sus padres, separados por punto: se sube por la cadena de padres hasta un valor
  sin padre (o inexistente) y se unen de arriba abajo («OC1A.OC1B»).
- En otro caso: el texto es directamente el dato de clave 22 del valor con ese ID único.

**MPP9.** El campo índice es un entero32 (normalmente en el bloque fijo) con el ID único del valor; el texto es el dato
variable de clave 1 de ese valor en «TBkndOutlCode».

Verificación: en el archivo de Project 2010 citado, la tarea 1 tiene en el campo 417 los bytes `01 07`, ID 1 y el GUID
del valor «OC1A»; la tarea 11, ID 2 → «OC1A.OC1B». El separador real lo define la máscara del código en Project (casi
siempre punto); la máscara no se lee. La variante de MPP9 queda **sin verificar** (no hay muestra).

## 5. Campos de empresa en MPP9

Los archivos MPP9 publicados en Project Server guardan algunos campos en un bloque aparte: el campo «Enterprise Data»
(tareas: ID 481; recursos: ID 341), en datos variables. Estructura:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Tamaño total |
| 4 | 4 | Número de elementos *n* |
| 8 | 8 × *n* | Pares (identificador completo del campo `u32`, offset `u32` del valor dentro del bloque) |
| … | … | Valores |

El valor de cada elemento va desde su offset hasta el offset del siguiente elemento (ordenando por offset) o hasta el
tamaño total. Se interpreta por el tipo del campo: texto UTF-16LE; fecha de 4 bytes; `f64` (número); `f64` / 100
(costo); `f64` / 60 000 horas (trabajo); duración como `i32` en décimas de minuto con código de unidad en el offset 4
(días si no cabe); `u16` (porcentaje). Un valor leído aquí **tiene preferencia** sobre el del mapa de campos.

Verificación: `mpp9enterprise.mpp`, tarea 0: bloque de 66 bytes con 4 elementos (`0x0B400419` en el offset 40,
`0x0B400440` en el 50, …), cuyos valores son los textos «EPT1» y «EPT40». Para el producto estos campos son
prescindibles (son campos «Enterprise…», que el modelo de salida no recoge).

## 6. Qué entra en el modelo de salida

- De cada tarea y recurso: los campos Text, Number, Date, Start, Finish, Cost, Duration, Flag y Outline Code con valor,
  identificados por su nombre interno en inglés seguido del número, sin espacios («Text1», «Number3», «Flag2»,
  «OutlineCode1»). No se incluyen los de empresa.
- Los alias: una lista de (entidad, campo, alias), con la entidad «tarea», «recurso» o «asignacion» y el campo con el
  mismo nombre interno.
