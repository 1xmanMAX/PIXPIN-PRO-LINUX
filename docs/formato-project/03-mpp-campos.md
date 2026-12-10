# 03. `.mpp` (MPP9/12/14): mapa de campos y tipos de almacenamiento

Cada tarea, recurso y asignación es un conjunto de **campos** (Nombre, Comienzo, Duración, Texto1…). Un campo puede
estar guardado en uno de cuatro sitios:

- en el **bloque fijo 0** del registro (el registro de «FixedData»), en un offset;
- en el **bloque fijo 1** (el registro de «Fixed2Data», solo MPP12/14), en un offset;
- en los **datos variables** («Var2Data»), bajo una clave;
- como **bits** del elemento meta del registro (marcas, hito, etc.).

Dónde está cada campo **no es fijo**: cambia entre versiones del archivo, entre versiones de la aplicación y hasta
entre dos archivos de la misma aplicación (cuando no hay línea base, sus campos pasan de los bloques fijos a los datos
variables y todo lo demás se corre). El archivo lo declara en un **mapa de campos**. Solo cuando el archivo no trae
mapa se recurre a las **ubicaciones por defecto** (anexo A).

## 1. El mapa de campos

### 1.1. Dónde está

En el «Props» de la carpeta del proyecto (documento 02, § 5):

| Entidad | Clave principal | Clave secundaria |
|---|---:|---:|
| Tareas | 131092 | 50331668 |
| Recursos | 131093 | 50331669 |
| Asignaciones | 131095 | 50331671 |

Se usa la principal si existe; si no, la secundaria; si no hay ninguna, las ubicaciones por defecto de la versión.

Observado en las muestras: todos los MPP12 y MPP14 traen las dos claves. De 238 archivos MPP9, 191 traen las dos, 44
(todos guardados por Project 2000–2003) traen solo la secundaria y 3 no traen ninguna. La secundaria es una versión
reducida del mapa (unos 300 campos de tarea frente a unos 1000) con las mismas ubicaciones para los campos que
comparten.

### 1.2. Formato

El valor es una sucesión de entradas de **28 bytes**, sin cabecera, hasta el final del bloque:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Máscara de bits (para los campos guardados como bits del meta; 0 en los demás) |
| 4 | 2 | **Offset en el bloque fijo**, o `0xFFFF` si el campo no está en un bloque fijo |
| 6 | 2 | En MPP9, el byte del offset 6 es la **clave de datos variables** del campo. En MPP12/14 es un número de orden interno que no se usa |
| 8 | 4 | Indicadores de la clase de almacenamiento (se observa `0x0A` en los fijos, `0x04` y `0x06` en los variables, `0x12`, `0x13`, `0x16` en los de bits): no se necesita |
| 12 | 4 | **Identificador completo del campo** (prefijo de entidad + ID; § 1.4) |
| 16 | 4 | Atributos: no se necesita |
| 20 | 2 | **Categoría** del dato (ver abajo) |
| 22 | 2 | Tamaño del dato en bytes cuando es fijo (2, 4, 8, 16; 512 para ciertos textos; 0 si es variable sin tamaño) |
| 24 | 4 | Número de bit (para los campos de bits) |

Categorías observadas (offset 20): `0x02` entero de 16 bits; `0x03` entero de 32 bits o duración; `0x05` número real;
`0x08` texto; `0x13` fecha y hora; `0x1D` binario o lista; `0x48` GUID; `0x65` importe o trabajo (real de 8 bytes);
`0x0B` y `0x64` **bits en el elemento meta**. El lector no necesita la categoría para saber el tipo (lo sabe por el ID
del campo), salvo para reconocer las dos últimas.

### 1.3. Cómo se interpreta cada entrada

Se recorren las entradas en orden, llevando la cuenta de «bloque fijo actual» (empieza en 0) y «último offset fijo
visto» (empieza en 0). Para cada entrada:

1. Si la categoría es `0x0B` o `0x64`: el campo está en bits del meta. (El lector no los toma de aquí: usa las
   posiciones del documento 04, § 3, que están verificadas; la máscara del mapa es informativa.)
2. Si no, y el offset fijo no es `0xFFFF`: el campo está en un bloque fijo. Si su offset es **menor que el último
   offset fijo visto**, es que empieza el bloque siguiente: se incrementa el bloque actual. Se anota el offset como
   último visto. El campo queda en (bloque actual, offset). Solo existen los bloques 0 y 1; lo que caiga en un tercer
   bloque se ignora.
3. Si no, y la clave de datos variables no es 0: el campo está en datos variables con esa clave. La clave es:
   - MPP9: el byte del offset 6 de la entrada;
   - MPP12 y MPP14: los 16 bits bajos del identificador del campo (es decir, **la clave es el propio ID**).
4. Si no: el campo no tiene ubicación en este archivo.

Mientras se recorre, se calcula para cada bloque fijo su **tamaño necesario**: el máximo de «offset + tamaño del tipo»
(tamaños en § 2) entre los campos conocidos situados en él. Sirve para detectar registros truncados (documento 02,
§ 7.3).

Los identificadores con el bit `0x8000` encendido en sus 16 bits bajos son campos personalizados de empresa (Project
Server): se pueden ignorar. Una entrada cuyo prefijo no sea el de la entidad que se está leyendo, o cuyo ID no figure
en el anexo A, se usa solo para el cómputo del paso 2 (cambio de bloque) y se descarta.

Verificación: en `generated/assignment-assignments/assignment-assignments-project2016-mpp14.mpp` el mapa de tareas
(clave 131092) mide 27 496 bytes = 982 entradas; las 88 primeras tienen offsets fijos crecientes de 0 a 194 (bloque
0); en la entrada 305 el offset vuelve a un valor bajo (campo GUID) y empieza el bloque 1, que incluye Comienzo,
Fin y Duración manual. Un lector de comprobación escrito con estas reglas reproduce nombre, nivel, comienzo, fin,
duración y porcentaje de las 8629 tareas de 579 muestras MPP9/12/14 (ver documento 13).

### 1.4. Identificadores de campo

Un identificador completo es un u32: los 16 bits altos dicen la entidad y los 16 bajos el campo.

| Prefijo (16 bits altos) | Entidad |
|---|---|
| `0x0B40` | Tarea |
| `0x0C40` | Recurso |
| `0x0F40` | Asignación |

Los ID (16 bits bajos) son los mismos números que usa el modelo de objetos de Project (constantes `pjTask…`,
`pjResource…`) y que MSPDI escribe en `FieldID` (documento 09). La lista completa está en el anexo A. Los nombres de campo
que da el anexo son rótulos en inglés para orientarse; lo que identifica a un campo en el archivo es solo su número.

**En MPP14 hay ID que cambian de significado** respecto a MPP9/MPP12, porque Project 2010 introdujo las tareas
programadas manualmente:

| ID | En MPP9 / MPP12 | En MPP14 |
|---:|---|---|
| 29 | Duración | Duración programada |
| 35 | Comienzo | Comienzo programado |
| 36 | Fin | Fin programado |
| 27 | Duración de línea base | Duración estimada de línea base |
| 43 | Comienzo de línea base | Comienzo estimado de línea base |
| 44 | Fin de línea base | Fin estimado de línea base |
| 482, 493, 504, 515, 526, 544, 555, 566, 577, 588 | Comienzo de línea base 1…10 | Comienzo estimado de línea base 1…10 |
| 483, 494, 505, 516, 527, 545, 556, 567, 578, 589 | Fin de línea base 1…10 | Fin estimado de línea base 1…10 |
| 487, 498, 509, 520, 531, 549, 560, 571, 582, 593 | Duración de línea base 1…10 | Duración estimada de línea base 1…10 |

Y en MPP14 aparecen ID nuevos para los valores «tal como los ve el usuario»: 1283 Comienzo, 1284 Fin, 1288 Duración
manual, 1289 su unidad, 1285/1286/1287 los textos de comienzo, fin y duración de las tareas manuales, 1299–1301
Comienzo/Fin/Duración de la línea base 0, y de tres en tres hasta 1329–1331 para la línea base 10. Cómo se combinan
«programado», «manual» y «estimado» está en el documento 04, § 4.

### 1.5. Ubicaciones por defecto

Cuando no hay mapa (solo se ha visto en MPP9 de Project 2000–2003), se usan las columnas «MPP9» del anexo A; las
columnas «MPP12» y «MPP14» se dan por completitud. En las tablas de § 7 la columna «Def. MPP9» repite ese dato para los
campos del producto, y las columnas «Observado» muestran dónde los ponen de verdad los mapas de las muestras (con
cuántos archivos), para que se vea la variación: **F0+88×162 F0+64×29** quiere decir «bloque fijo 0, offset 88 en 162
archivos y offset 64 en otros 29».

## 2. Tipos de almacenamiento

Los nombres de tipo de esta tabla son los que usa el anexo A. «Fijo» es cómo se lee en un bloque fijo (y cuánto
ocupa); «Variable», cómo se lee cuando está en datos variables.

| Tipo | Fijo (bytes) | Lectura en bloque fijo | Lectura en datos variables |
|---|---:|---|---|
| fecha-hora | 4 | Fecha y hora (§ 3) | Igual, si el bloque mide al menos 4 bytes y no mide 512; si no, sin valor. Puede ser referencia a lista (documento 06) |
| entero32 | 4 | `i32` | `i32` (0 si el bloque mide menos de 4) |
| entero16 | 2 | `u16` | `u16` |
| duración | 4 | `i32` en décimas de minuto + unidad (§ 4) | Igual, si el bloque mide al menos 4 y no mide 512 |
| unidad-tiempo | 2 | Código de unidad (§ 5) | `u16`, mismo código |
| porcentaje | 2 | `u16`; válido de 0 a 100, otro valor = sin valor | `u16` tal cual |
| moneda | 8 | `f64` en centésimas: valor = dato / 100. Si el valor absoluto del dato es menor que 0,1 se toma 0 | Igual |
| unidades | 8 | `f64` en centésimas de porcentaje: valor = dato / 100, donde 100 significa «100 %» (una persona a tiempo completo) | — |
| trabajo | 8 | `f64` en milésimas de minuto: horas = dato / 60 000. Si el valor absoluto del dato es menor que 1000 se toma 0 | Igual |
| tasa | 8 | `f64`: importe **por hora**, en unidades de moneda (sin escalar) | — |
| número | — | — | `f64`. Puede ser referencia a lista |
| texto | — | — | UTF-16LE hasta el nulo. Puede ser referencia a lista |
| notas | — | — | Texto de 8 bits hasta el nulo, normalmente RTF (documento 04, § 10) |
| booleano | 2 | `u16` distinto de 0 | `u16` distinto de 0 |
| restricción | 2 | `u16`: código de tipo de restricción (§ 6) | — |
| prioridad | 2 | `u16`: 0 a 1000 (500 = media) en MPP9/12/14 | — |
| tipo-tarea | 2 | `u16`: 0 unidades fijas, 1 duración fija, 2 trabajo fijo | — |
| acumulación | 2 | `u16`: 1 al comienzo, 2 al fin, 3 prorrateo | `u16` |
| retraso | 2 | `u16` en décimas de minuto: horas = dato / 600 | `u16`, igual |
| unidad-tasa | 2 | `u16`: 1 minuto, 2 hora, 3 día, 4 semana, 5 mes, 7 año (la unidad en que el usuario ve la tasa) | `u16` |
| unidad-trabajo | 1 | `u8`; 0 = sin valor | `u8` |
| grupo-trabajo | 2 | `u16` | `u16` |
| guid | 16 | 16 bytes; todo ceros = sin valor | 16 bytes |
| binario | — | — | El bloque tal cual, con estructura propia de cada campo |

Reglas comunes:

- Un campo de bloque fijo cuyo offset es mayor o igual que el tamaño real del registro no tiene valor.
- Un `f64` que no sea un número (NaN) se toma como 0.
- Verificado con `mpp9resource.mpp`, `mpp12resource.mpp` y `mpp14resource.mpp` contra `mspdiresource.xml` (el mismo
  proyecto): tasa estándar 50, 75 y 100 por hora y de horas extra 100, 150 y 200 (el dato crudo coincide con el XML);
  trabajo 80 h, 24 h, 24 h; costo 4000, 1800, 2400 (dato / 100); capacidad máxima 100 (dato 10 000 / 100). Y con
  `generated/resource-misc`: costo por uso 1,23 y 4,56 (dato 123 y 456).

## 3. Fechas y horas

### 3.1. Fecha y hora (4 bytes)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Hora: **décimas de minuto** desde medianoche (`u16`; 4800 = 08:00; 10 200 = 17:00) |
| 2 | 2 | Fecha: **días desde el 31 de diciembre de 1983** (`u16`; 1 = 1 de enero de 1984) |

- Fecha = 65535, o fecha ≤ 1: **sin valor**. (El día 1, 1-ene-1984, es el valor «vacío» que Project deja en muchos
  campos, y se trata como ausencia de fecha.)
- Hora = 65535: se toma 0 (medianoche).
- La hora se trunca a minutos enteros (no se redondea).
- Salvaguarda contra basura: si la fecha es menor que 100 y la hora no es un número entero de minutos (el dato no es
  múltiplo de 10), se considera sin valor.
- No hay zona horaria: es la hora local del proyecto.
- Intervalo representable: de 1984-01-02 a 2163-06-04; Project solo usa hasta 2149-12-31.

Verificación: en `mpp9resource.mpp` el registro de la asignación de ID único 5 trae en el offset 12 (su campo
Comienzo) los bytes `C0 12 51 20`: hora 4800 (08:00) y día 8273, es decir, viernes 2006-08-25 08:00, dentro del
intervalo del proyecto. El comienzo del proyecto de `dump/c.mpp` (2025-11-28 08:00) y los comienzos y fines de las 8629
tareas comparadas con el oráculo salen del mismo modo.

### 3.2. Solo fecha (2 bytes)

`u16` con los días desde el 31 de diciembre de 1983; 65535 = sin valor. Se usa en calendarios (documento 05) y en las
referencias a listas de valores.

### 3.3. Solo hora (2 bytes)

`u16` en décimas de minuto desde medianoche. Minutos = dato / 10 (división entera); si pasa de un día (≥ 14 400) se
toma el resto de dividir por 1440 minutos.

## 4. Duraciones

Una duración se guarda como un `i32` en **décimas de minuto de tiempo laborable**, más un código de **unidad** que
solo indica cómo quiere verla el usuario. El valor −1 significa «sin valor».

Para expresar la duración en su unidad se divide el dato por:

| Unidad | Divisor |
|---|---|
| minutos | 10 |
| horas | 600 |
| días | minutos por día × 10 (4800 con el valor habitual de 480) |
| semanas | minutos por semana × 10 (24 000) |
| meses | minutos por día × días por mes × 10 (96 000) |
| minutos transcurridos | 10 |
| horas transcurridas | 600 |
| días transcurridos | 14 400 (24 h) |
| semanas transcurridas | 100 800 (7 días de 24 h) |
| meses transcurridos | 432 000 (30 días de 24 h) |
| porcentaje, porcentaje transcurrido | 1 (el dato tal cual) |

«Minutos por día», «minutos por semana» y «días por mes» son las propiedades del proyecto (documento 02, § 5); si
alguna vale 0, el resultado de esa conversión es 0. Las posposiciones de los vínculos de MPP9/12/14 usan esta misma
tabla (documento 04, § 7); las de MPP8 usan divisores fijos (documento 07).

**De dónde sale la unidad de una duración.** Cada campo de duración tiene asociado un campo de tipo «unidad-tiempo»
(columna «Unid.» del anexo A):

| Duraciones | Campo que guarda la unidad |
|---|---|
| Duración (ID 29), Duración programada, Duración real (28), Duración restante (31), Holgura libre (21), Holguras de comienzo y fin | ID **181** (el anexo lo llama «Actual Duration Units»; es en realidad el formato de la duración de la tarea) |
| Duración manual (1288) | ID 1289 |
| Duración de línea base (27 o 1301) y estimada | ID 179 |
| Duración de línea base *n* | ID propio de cada línea base (488, 499, 510, 521, 532, 550, 561, 572, 583, 594) |
| Retraso por redistribución (20) | ID 178 |
| Duración1…10 (campos personalizados) | «Duración*n* Units», un ID por campo (anexo A) |

Si el campo de unidad no existe en el archivo o no se puede leer: para una duración en bloque fijo se usa la **unidad
de duración por defecto del proyecto** (propiedad 37748757); para una duración en datos variables, **horas**.

El campo con ID 152 («Duration Units») existe pero no es el que gobierna la duración de la tarea.

Verificación: 8594 duraciones de tareas de las muestras (en minutos, horas, días, semanas y meses) coinciden con el
oráculo leyendo la unidad del campo 181.

## 5. Códigos de unidad de tiempo

Un `u16` del que solo cuentan los **5 bits bajos** (se aplica la máscara `0x1F`):

| Código | Unidad | Código | Unidad |
|---:|---|---:|---|
| 3 | minutos | 4 | minutos transcurridos |
| 5 | horas | 6 | horas transcurridas |
| 7 | días | 8 | días transcurridos |
| 9 | semanas | 10 | semanas transcurridas |
| 11 | meses | 12 | meses transcurridos |
| 19 | porcentaje | 20 | porcentaje transcurrido |
| 21 | «ninguna»: se usa la unidad por defecto del proyecto | otro | días |

Los bits por encima del quinto son indicadores; el bit `0x20` corresponde a «duración estimada» (la que Project
muestra con «?»), por analogía con MSPDI, donde los formatos 35–44 son los 3–12 con ese bit **(sin verificar en
`.mpp`)**. No existe código para años.

## 6. Códigos enumerados

**Tipo de restricción** (`u16`):

| Código | Restricción |
|---:|---|
| 0 | Lo antes posible |
| 1 | Lo más tarde posible |
| 2 | Debe comenzar el |
| 3 | Debe finalizar el |
| 4 | No comenzar antes del |
| 5 | No comenzar después del |
| 6 | No finalizar antes del |
| 7 | No finalizar después del |

Cualquier otro valor se trata como 0.

**Prioridad**: en MPP9/12/14 es un número de 0 a 1000 (500 = media, 1000 = «no redistribuir»).

**Tipo de vínculo** (en los registros de vínculos, documento 04, § 7): 0 = fin-fin (FF), 1 = fin-comienzo (FC),
2 = comienzo-fin (CF), 3 = comienzo-comienzo (CC).

## 7. Los campos que necesita el producto

### 7.1. Tareas

| Campo | ID 9/12 | ID 14 | Tipo | Unid. | Def. MPP9 | Observado MPP9 | Observado MPP12 | Observado MPP14 |
|---|---:|---:|---|---:|---|---|---|---|
| Unique ID | 86 | 86 | entero32 |  | F0+0 | F0+0×191 | F0+0×178 | F0+4×84 F0+0×80 |
| ID | 23 | 23 | entero32 |  | F0+4 | F0+4×191 | F0+4×178 | F0+0×84 F0+4×80 |
| Name | 14 | 14 | texto |  | V11 | V11×162 V26×29 | V14×178 | V14×164 |
| WBS | 16 | 16 | texto |  | V10 | V10×162 V25×29 | V16×178 | V16×164 |
| Outline Level | 85,249 | 85,249 | entero16 |  | F0+40 | F0+40×191 | F0+40×178 | F0+172×84 F0+40×80 |
| Parent Task Unique ID | 160 | 160 | entero32 |  | F0+36 | F0+36×191 | F0+36×178 | F0+142×84 F0+36×80 |
| Start | 35,1283 | 1283 | fecha-hora |  | F0+88 | F0+88×162 F0+64×29 | F0+88×147 F0+64×31 | F1+50×164 |
| Finish | 36,1284 | 1284 | fecha-hora |  | F0+92 | F0+92×162 F0+68×29 | F0+92×147 F0+68×31 | F1+54×164 |
| Duration | 29 | — | duración | 181 | F0+60 | F0+60×162 F0+42×29 | F0+60×147 F0+42×31 |  |
| Actual Duration Units | 181 | 181 | unidad-tiempo |  | F0+64 | F0+64×162 F0+46×29 | F0+64×147 F0+46×31 | F0+164×84 F0+46×80 |
| Scheduled Start | 1338 | 35,1338 | fecha-hora |  | — |  |  | F0+96×84 F0+64×80 |
| Scheduled Finish | 1339 | 36,1339 | fecha-hora |  | — |  |  | F0+100×84 F0+68×80 |
| Scheduled Duration | 1340 | 29,1340 | duración | 181 | — |  |  | F0+84×84 F0+42×80 |
| Manual Duration | 1288 | 1288 | duración |  | — |  |  | F1+58×164 |
| Manual Duration Units | 1289 | 1289 | unidad-tiempo |  | — |  |  | F1+62×164 |
| Start Text | 1285 | 1285 | texto |  | — |  |  | V1285×164 |
| Finish Text | 1286 | 1286 | texto |  | — |  |  | V1286×164 |
| Duration Text | 1287 | 1287 | texto |  | — |  |  | V1287×164 |
| Work | 0 | 0 | trabajo |  | F0+168 | F0+168×162 F0+126×29 | F0+168×147 F0+126×31 | F0+8×84 F0+126×80 |
| Actual Start | 41 | 41 | fecha-hora |  | F0+96 | F0+96×162 F0+72×29 | F0+96×147 F0+72×31 | F0+120×84 F0+72×80 |
| Actual Finish | 42 | 42 | fecha-hora |  | F0+100 | F0+100×162 F0+76×29 | F0+100×147 F0+76×31 | F0+124×84 F0+76×80 |
| Early Start | 37 | 37 | fecha-hora |  | F0+148 | F0+148×162 F0+106×29 | F0+148×147 F0+106×31 | F0+104×84 F0+106×80 |
| Early Finish | 38 | 38 | fecha-hora |  | F0+8 | F0+8×191 | F0+8×178 | F0+108×84 F0+8×80 |
| Late Start | 39 | 39 | fecha-hora |  | F0+12 | F0+12×191 | F0+12×178 | F0+112×84 F0+12×80 |
| Late Finish | 40 | 40 | fecha-hora |  | F0+152 | F0+152×162 F0+110×29 | F0+152×147 F0+110×31 | F0+116×84 F0+110×80 |
| Percent Complete | 32 | 32 | porcentaje |  | F0+122 | F0+122×162 F0+90×29 | F0+122×147 F0+90×31 | F0+92×84 F0+90×80 |
| Percent Work Complete | 33 | 33 | porcentaje |  | F0+124 | F0+124×162 F0+92×29 | F0+124×147 F0+92×31 | F0+94×84 F0+92×80 |
| Free Slack | 21 | 21 | duración | 181 | F0+24 | F0+24×191 | F0+24×178 | F0+74×84 F0+24×80 |
| Cost | 5 | 5 | moneda |  | F0+200 | F0+200×162 F0+150×29 | F0+200×147 F0+150×31 | F0+32×84 F0+150×80 |
| Actual Cost | 7 | 7 | moneda |  | F0+216 | F0+216×162 F0+166×29 | F0+216×147 F0+166×31 | F0+40×84 F0+166×80 |
| Fixed Cost | 8 | 8 | moneda |  | F0+208 | F0+208×162 F0+158×29 | F0+208×147 F0+158×31 | F0+48×84 F0+158×80 |
| Constraint Type | 17 | 17 | restricción |  | F0+80 | F0+80×162 F0+56×29 | F0+80×147 F0+56×31 | F0+64×84 F0+56×80 |
| Constraint Date | 18 | 18 | fecha-hora |  | F0+112 | F0+112×162 F0+80×29 | F0+112×147 F0+80×31 | F0+66×84 F0+80×80 |
| Deadline | 437 | 437 | fecha-hora |  | F0+164 | F0+164×162 F0+122×29 | F0+164×147 F0+122×31 | F0+182×84 F0+122×80 |
| Priority | 25 | 25 | prioridad |  | F0+120 | F0+120×162 F0+88×29 | F0+120×147 F0+88×31 | F0+78×84 F0+88×80 |
| Calendar Unique ID | 401 | 401 | entero32 |  | F0+160 | F0+160×162 F0+118×29 | F0+160×147 F0+118×31 | F0+178×84 F0+118×80 |
| Notes | 15,94 | 15,94 | notas |  | V144 | V144×162 V159×29 | V15×178 | V15×164 |
| Hyperlink Data | 215 | 215 | binario |  | V133 | V133×162 V148×29 | V215×178 | V215×164 |
| Created | 93 | 93 | fecha-hora |  | F0+130 | F0+130×162 F0+98×29 | F0+130×147 F0+98×31 | F0+128×84 F0+98×80 |
| Subproject Task ID | 255 | 255 | entero32 |  | V79 | V79×162 V94×29 | V255×178 | V255×164 |
| Subproject Task Unique ID | 242 | 242 | entero32 |  | V9 | V9×162 V24×29 | V242×178 | V242×164 |
| Enterprise Data | 481 | 481 | binario |  | V163 | V163×162 V178×29 | V481×178 | V481×164 |
| Baseline Start | 43,1299 | 1299 | fecha-hora |  | F0+104 | F0+104×162 V9×29 | F0+104×147 V43×31 | V1299×164 |
| Baseline Finish | 44,1300 | 1300 | fecha-hora |  | F0+108 | F0+108×162 V10×29 | F0+108×147 V44×31 | V1300×164 |
| Baseline Duration | 27,1301 | 1301 | duración | 179 | F0+74 | F0+74×162 V7×29 | F0+74×147 V27×31 | V1301×164 |
| Baseline Duration Units | 179 | 179 | unidad-tiempo |  | F0+78 | F0+78×162 V8×29 | F0+78×147 V179×31 | V179×164 |
| Baseline Work | 1 | 1 | trabajo |  | F0+176 | F0+176×162 V14×29 | F0+176×147 V1×31 | V1×164 |
| Baseline Cost | 6 | 6 | moneda |  | F0+232 | F0+232×162 V15×29 | F0+232×147 V6×31 | V6×164 |
| Baseline Estimated Start | — | 43 | fecha-hora |  | — |  |  | V43×164 |
| Baseline Estimated Finish | — | 44 | fecha-hora |  | — |  |  | V44×164 |
| Baseline Estimated Duration | — | 27 | duración |  | — |  |  | V27×164 |

Notas:

- **ID** e **ID único** intercambian su posición entre Project 2010 (ID único en el offset 0, ID en el 4, como en MPP9
  y MPP12) y Project 2013+ (ID en el 0, ID único en el 4). Hay que leerlos siempre por el mapa.
- **Outline Number** (número de esquema), **Total Slack** (holgura total) y **Critical** no tienen ubicación: se
  calculan (documento 08).
- **Hyperlink Data**: bloque binario; ver documento 04, § 11.
- **Enterprise Data**: solo interesa en MPP9; ver documento 06, § 5.
- Las líneas base 1 a 10 siguen el patrón de la 0. ID por línea base *n* = 1…10, en este orden: comienzo, fin,
  duración, unidad de duración, trabajo, costo (en MPP9/12 los tres primeros; en MPP14 esos mismos ID son los valores
  «estimados» y los definitivos son los de la última columna):

| *n* | Comienzo | Fin | Duración | Unidad | Trabajo | Costo | Comienzo/Fin/Duración en MPP14 |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 482 | 483 | 487 | 488 | 485 | 484 | 1302 / 1303 / 1304 |
| 2 | 493 | 494 | 498 | 499 | 496 | 495 | 1305 / 1306 / 1307 |
| 3 | 504 | 505 | 509 | 510 | 507 | 506 | 1308 / 1309 / 1310 |
| 4 | 515 | 516 | 520 | 521 | 518 | 517 | 1311 / 1312 / 1313 |
| 5 | 526 | 527 | 531 | 532 | 529 | 528 | 1314 / 1315 / 1316 |
| 6 | 544 | 545 | 549 | 550 | 547 | 546 | 1317 / 1318 / 1319 |
| 7 | 555 | 556 | 560 | 561 | 558 | 557 | 1320 / 1321 / 1322 |
| 8 | 566 | 567 | 571 | 572 | 569 | 568 | 1323 / 1324 / 1325 |
| 9 | 577 | 578 | 582 | 583 | 580 | 579 | 1326 / 1327 / 1328 |
| 10 | 588 | 589 | 593 | 594 | 591 | 590 | 1329 / 1330 / 1331 |

  Las líneas base 1–10 no existen en archivos sin mapa (Project 2000–2003 guardaba solo la línea base 0 en el registro;
  las demás, si existen, aparecen en el mapa como datos variables).

### 7.2. Recursos

| Campo | ID 9/12 | ID 14 | Tipo | Unid. | Def. MPP9 | Observado MPP9 | Observado MPP12 | Observado MPP14 |
|---|---:|---:|---|---:|---|---|---|---|
| Unique ID | 27 | 27 | entero32 |  | F0+0 | F0+0×191 | F0+0×178 | F0+4×84 F0+0×80 |
| ID | 0 | 0 | entero32 |  | F0+4 | F0+4×191 | F0+4×178 | F0+0×84 F0+4×80 |
| Name | 1 | 1 | texto |  | V1 | V1×169 V3×22 | V1×178 | V1×164 |
| Initials | 2 | 2 | texto |  | V3 | V3×169 V5×22 | V2×178 | V2×164 |
| Group | 3 | 3 | texto |  | V4 | V4×169 V6×22 | V3×178 | V3×164 |
| Email Address | 35 | 35 | texto |  | V6 | V6×169 V8×22 | V35×178 | V35×164 |
| Material Label | 299 | 299 | texto |  | V8 | V8×169 V10×22 | V299×178 | V299×164 |
| Max Units | 4 | 4 | unidades |  | F0+44 | F0+44×191 | F0+44×178 | F0+8×84 F0+44×80 |
| Standard Rate | 6 | 6 | tasa |  | F0+28 | F0+28×191 | F0+28×178 | F0+16×84 F0+28×80 |
| Standard Rate Units | 70 | 70 | unidad-tasa |  | F0+8 | F0+8×191 | F0+8×178 | F0+166×84 F0+8×80 |
| Overtime Rate | 7 | 7 | tasa |  | F0+36 | F0+36×191 | F0+36×178 | F0+24×84 F0+36×80 |
| Overtime Rate Units | 71 | 71 | unidad-tasa |  | F0+10 | F0+10×191 | F0+10×178 | F0+168×84 F0+10×80 |
| Cost Per Use | 18 | 18 | moneda |  | F0+84 | F0+84×169 F0+76×22 | F0+84×116 F0+76×62 | F0+72×84 F0+84×80 |
| Cost | 12 | 12 | moneda |  | F0+140 | F0+140×169 F0+132×22 | F0+140×116 F0+132×62 | F0+40×84 F0+140×80 |
| Work | 13 | 13 | trabajo |  | F0+52 | F0+52×191 | F0+52×178 | F0+48×84 F0+52×80 |
| Notes | 20,28 | 20,28 | notas |  | V124 | V124×169 V126×22 | V20×178 | V20×164 |
| Type | 300 | 300 | tipo-recurso |  | — |  |  |  |
| Code | 10 | 10 | texto |  | V5 | V5×169 V7×22 | V10×178 | V10×164 |
| Accrue At | 19 | 19 | acumulación |  | F0+12 | F0+12×191 | F0+12×178 | F0+80×84 F0+12×80 |
| Enterprise Data | 341 | 341 | binario |  | V143 | V143×169 V145×22 | V341×178 | V341×164 |
| Calendar Unique ID | — | — | entero32 |  | — |  |  |  |
| Workgroup | 272 | 272 | grupo-trabajo |  | F0+14 | F0+14×191 | F0+14×178 | F0+170×84 F0+14×80 |

Notas:

- El **tipo de recurso** (trabajo, material, costo) no es un campo: son bits del meta (documento 04, § 5).
- El **calendario del recurso** tampoco: se sabe por los registros de calendarios (documento 05, § 2).
- Las tasas están siempre **por hora**. «Standard Rate Units» solo dice en qué unidad las muestra Project (un recurso
  de 400 al día se guarda como 50 con unidad 3 = día, si el día tiene 8 horas). El producto usa el valor por hora.
- Existe un recurso de ID único 0 e ID 0, sin nombre, en todos los archivos: es interno de Project (ver documento 04,
  § 5).

### 7.3. Asignaciones

| Campo | ID 9/12 | ID 14 | Tipo | Unid. | Def. MPP9 | Observado MPP9 | Observado MPP12 | Observado MPP14 |
|---|---:|---:|---|---:|---|---|---|---|
| Unique ID | 0 | 0 | entero32 |  | F0+0 | F0+0×191 | F0+0×178 | F0+0×164 |
| Task Unique ID | 1 | 1 | entero32 |  | F0+4 | F0+4×191 | F0+4×178 | F0+4×164 |
| Resource Unique ID | 2 | 2 | entero32 |  | F0+8 | F0+8×191 | F0+8×178 | F0+8×164 |
| Assignment Units | 7 | 7 | unidades |  | F0+54 | F0+54×162 F0+46×29 | F0+54×147 F0+46×31 | F0+12×84 F0+46×80 |
| Work | 8 | 8 | trabajo |  | F0+62 | F0+62×162 F0+54×29 | F0+62×147 F0+54×31 | F0+20×84 F0+54×80 |
| Actual Work | 10 | 10 | trabajo |  | F0+70 | F0+70×162 F0+62×29 | F0+70×147 F0+62×31 | F0+28×84 F0+62×80 |
| Remaining Work | 12 | 12 | trabajo |  | F0+86 | F0+86×162 F0+78×29 | F0+86×147 F0+78×31 | F0+44×84 F0+78×80 |
| Cost | 26 | 26 | moneda |  | F0+102 | F0+102×162 F0+86×29 | F0+102×147 F0+86×31 | F0+68×84 F0+86×80 |
| Actual Cost | 28 | 28 | moneda |  | F0+110 | F0+110×162 F0+94×29 | F0+110×147 F0+94×31 | F0+76×84 F0+94×80 |
| Start | 20 | 20 | fecha-hora |  | F0+12 | F0+12×191 | F0+12×178 | F0+52×84 F0+12×80 |
| Finish | 21 | 21 | fecha-hora |  | F0+16 | F0+16×191 | F0+16×178 | F0+56×84 F0+16×80 |
| Actual Start | 22 | 22 | fecha-hora |  | — |  |  |  |
| Actual Finish | 23 | 23 | fecha-hora |  | — |  |  |  |
| Assignment Delay | 25 | 25 | retraso |  | F0+24 | F0+24×191 | F0+24×178 | F0+64×84 F0+24×80 |
| Notes | 71 | 71 | notas |  | V6 | V6×162 V11×29 | V71×178 | V71×164 |
| Baseline Start | 146 | 146 | fecha-hora |  | F0+36 | F0+36×162 V1×29 | F0+36×147 V146×31 | V146×164 |
| Baseline Work | 16 | 16 | trabajo |  | F0+94 | F0+94×162 V3×29 | F0+94×147 V16×31 | V16×164 |
| Baseline Cost | 32 | 32 | moneda |  | F0+126 | F0+126×162 V4×29 | F0+126×147 V32×31 | V32×164 |

Notas:

- «Recurso ID único» vale **−65535** (`0xFFFF0001`) cuando la asignación no tiene recurso (trabajo asignado a la tarea
  sin recurso).
- Las unidades son un porcentaje: 100 = el recurso al 100 %.
