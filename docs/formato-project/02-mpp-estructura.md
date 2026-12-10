# 02. Estructura de un `.mpp`: carpetas, flujos y bloques de datos

Vale para `.mpp` (proyecto) y `.mpt` (plantilla): por dentro son iguales. Lo propio de Project 98 (MPP8) está en el
documento 07; aquí se describe lo común y, en detalle, MPP9, MPP12 y MPP14.

## 1. Identificar la versión: el flujo «\x01CompObj»

En la raíz del archivo compuesto hay un flujo llamado «\x01CompObj» (primer carácter de código 1). Contenido:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 28 | Cabecera (no se usa) |
| 28 | 4 | Longitud *a* de la primera cadena, en bytes, incluido el terminador 0 |
| 32 | *a* | **Nombre de la aplicación**, en caracteres de 8 bits |
| 32 + *a* | 4 | Longitud *b* de la segunda cadena |
| 36 + *a* | *b* | **Formato del archivo** |
| … | 4 + *c* | Tercera cadena (identificador de clase, p. ej. `MSProject.Project.9`): no se usa |

Valores observados en 609 muestras:

| Nombre de la aplicación | Formato | Carpeta del proyecto | Cuántas |
|---|---|---|---:|
| `Microsoft Project 8.0` | `MSProject.MPP8` | «␠␠␠1» | 29 |
| `Microsoft Project 9.0` | `MSProject.MPP9` | «␠␠␠19» | 109 |
| `Microsoft Project 12.0` | `MSProject.MPP9` | «␠␠␠19» | 54 |
| `Microsoft Project 12.0` | `MSProject.MPP12` | «␠␠␠112» | 58 |
| `Microsoft.Project 14.0` / `15.0` / `16.0` | `MSProject.MPP9` | «␠␠␠19» | 75 |
| `Microsoft.Project 14.0` / `15.0` / `16.0` | `MSProject.MPP12` | «␠␠␠112» | 120 |
| `Microsoft.Project 14.0` / `15.0` / `16.0` | `MSProject.MPP14` | «␠␠␠114» | 164 |

Reglas:

- **Versión del archivo** = la del formato: `MSProject.MPP8` → 8; `MSProject.MPP9` → 9; `MSProject.MPP12` → 12;
  `MSProject.MPP14` → 14. Las plantillas usan `MSProject.MPT8`, `MSProject.MPT9`, `MSProject.MPT12`, `MSProject.MPT14`, y
  la plantilla global `MSProject.GLOBAL9`, `GLOBAL12`, `GLOBAL14`: se tratan como la versión correspondiente
  **(sin verificar: el juego de muestras no trae plantillas)**.
- **Versión de la aplicación** = el número entero que sigue a «Microsoft Project » en el nombre de la aplicación, antes
  de «.0». Atención: de Project 2010 en adelante el nombre lleva un **punto** en lugar de espacio
  («Microsoft.Project 14.0»); hay que aceptar cualquier carácter en esa posición. Los archivos MPP9 guardados por
  Project 2000, 2002 y 2003 dicen todos «9.0».
- `Microsoft Project 4.0` (o un formato `MSProject.MPP4`) es Project 4.x/95: no soportado.
- Cualquier otro formato, o la falta de este flujo: el archivo no es de Project.
- La carpeta del proyecto se elige **por el formato de este flujo**, no por las carpetas que existan: tres muestras
  MPP12 (`mpp12filter.mpp`, `mpp12group.mpp`, `mpp12viewstate.mpp`) contienen a la vez «␠␠␠112» y una carpeta «␠␠␠19»
  sobrante de una versión anterior del mismo archivo; hay que leer «␠␠␠112».

La versión de la aplicación importa en MPP14: Project 2013 y posteriores (aplicación ≥ 15) cambiaron la posición de
varios datos respecto a Project 2010 (aplicación 14). En este documento, «**MPP14/2010**» es aplicación = 14 y
«**MPP14/2013+**» es aplicación ≥ 15.

## 2. Árbol de carpetas y flujos

```
raíz
├── «\x01CompObj»                      identificación (§ 1)
├── «\x05SummaryInformation»           resumen del documento (documento 01)
├── «\x05DocumentSummaryInformation»
├── «Props9» | «Props12» | «Props14»   propiedades de la raíz (contraseña, cifrado)   [MPP8: «Props»]
├── «␠␠␠19» | «␠␠␠112» | «␠␠␠114»      CARPETA DEL PROYECTO                            [MPP8: «␠␠␠1»]
│   ├── «Props»                        propiedades del proyecto (§ 5)
│   ├── «TBkndTask»                    tareas
│   ├── «TBkndRsc»                     recursos
│   ├── «TBkndAssn»                    asignaciones
│   ├── «TBkndCons»                    vínculos entre tareas
│   ├── «TBkndCal»                     calendarios
│   └── «TBkndOutlCode»                listas de valores de códigos de esquema y campos con lista
└── «␠␠␠29» | «␠␠␠212» | «␠␠␠214»      carpeta de vistas, tablas, filtros (no se usa)  [MPP8: «␠␠␠2»]
```

Los nombres de las carpetas del proyecto empiezan con **tres espacios**. Dentro de cada carpeta «TBknd…» de
MPP9/12/14 hay, según el caso:

| Flujo | Contenido | Versiones |
|---|---|---|
| «FixedMeta» | Índice de los registros de «FixedData» | 9, 12, 14 |
| «FixedData» | Registros de tamaño fijo (bloque fijo 0) | 9, 12, 14 |
| «Fixed2Meta» | Índice de «Fixed2Data» | 12, 14 |
| «Fixed2Data» | Segunda parte de cada registro (bloque fijo 1) | 12, 14 |
| «VarMeta» | Índice de los datos variables | 9, 12, 14 |
| «Var2Data» | Datos variables (textos, notas, valores que no caben en el registro fijo) | 9, 12, 14 |
| «Props» | Propiedades de la tabla (alias de campos personalizados, etc.) | 9 (a veces), 12, 14 |

MPP14 trae además carpetas que el producto no necesita («TBkndAttachment», «TBkndChecklistItem», «TBkndConversation»,
«TBkndLabel», «TBkndLabelAssociation»…). Una carpeta o flujo que falte se trata como vacío; solo son imprescindibles
el «Props» de la raíz, la carpeta del proyecto y su «Props».

## 3. Contraseña y cifrado

El flujo de propiedades de la **raíz** («Props9», «Props12», «Props14») es un bloque de propiedades (§ 4) con estas
claves:

| Clave | Tipo | Significado |
|---:|---|---|
| 893386752 | u8 | Indicadores de protección: bit 0 = tiene **contraseña de lectura**; bit 1 = tiene contraseña de escritura |
| 893386756 | 20 bytes (o más) | Huella de la contraseña de lectura (ofuscada) |
| 893386757 | 20 bytes (o más) | Huella de la contraseña de escritura |
| 893386759 | u8 | **Código de cifrado** |
| 893386760 | texto | Ruta del archivo cuando se guardó |

Reglas:

1. **Detección.** Si el bit 0 de los indicadores está encendido, el archivo tiene contraseña de lectura y el lector
   debe detenerse con el error «tiene contraseña». En MPP14 se exige además que exista la clave 893386756 (hay archivos
   MPP14 con el bit encendido y sin huella que se abren sin contraseña en Project) **(esta salvedad no se pudo comprobar
   con muestras: todas las muestras con contraseña son MPP9)**.
2. Una contraseña **solo de escritura** (indicadores = 2) no impide leer y no cifra nada.
3. **Cifrado.** Cuando los indicadores son distintos de cero y el código de cifrado no es cero, ciertos flujos están
   ofuscados: cada byte del flujo está combinado por O-exclusivo (XOR) con el byte `0xFF − código`. Si el código es
   cero, no hay cifrado. Los flujos afectados son:
   - el «Props» de la carpeta del proyecto;
   - «FixedData» y «Fixed2Data» de recursos, calendarios, asignaciones y vínculos; en **MPP9**, también el «FixedData»
     de tareas;
   - los «Props» de «TBkndTask» y «TBkndRsc».
   Los flujos «FixedMeta», «Fixed2Meta», «VarMeta» y «Var2Data» no se cifran, ni tampoco (en MPP12 y MPP14) el
   «FixedData»/«Fixed2Data» de tareas ni el «Props» de «TBkndAssn».

Como el código de cifrado está en claro, el contenido de un archivo «con contraseña de lectura» es técnicamente
legible; el producto, aun así, lo rechaza por respeto a la protección.

Verificación (cuatro muestras MPP9): `legacy/readpassword9.mpp` (indicadores 1, código 30),
`password-protected-mpp9.mpp` (1, código 170), `legacy/bothpassword9.mpp` (3, código 29) y `legacy/writepassword9.mpp`
(2, código 0). En las tres primeras, aplicar XOR con `0xFF − código` al «Props» del proyecto devuelve una cabecera
válida (los dos primeros u32 iguales, como en § 4); en la cuarta el flujo ya está en claro. La lista exacta de flujos
cifrados en MPP12/MPP14 queda **sin verificar** (no hay muestras cifradas de esas versiones).

## 4. Bloque de propiedades («Props»)

Es un diccionario de clave numérica → bytes. Lo usan el «Props» de la raíz, el del proyecto y los de las tablas.

Cabecera (16 bytes):

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Tamaño de los datos (no se necesita) |
| 4 | 4 | El mismo valor repetido |
| 8 | 4 | Desconocido |
| 12 | 2 | **Número de elementos** |
| 14 | 2 | Desconocido |

A partir del offset 16 van los elementos, uno tras otro:

| Offset en el elemento | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | **Tamaño** *t* de los datos, en bytes |
| 4 | 4 | **Clave** |
| 8 | 4 | Indicador del tipo de dato (se observan 0, 2, 4 y 9): no se necesita |
| 12 | *t* | Datos |
| 12 + *t* | 0 o 1 | Un byte de relleno si *t* es impar (cada elemento empieza en posición par) |

La lectura termina al completar el número de elementos, o antes si un tamaño es menor que 1 o mayor que lo que queda.
Si una clave se repite, vale la última.

Los datos se interpretan según la clave: `u8`, `u16`, `i32`, `f64` al principio de los datos; texto UTF-16LE hasta el
primer `0x0000`; fecha y hora de 4 bytes (documento 03, § 3); o un bloque binario con estructura propia.

Verificación: con estas reglas, los 583 «Props» de proyecto de las muestras MPP9/12/14 (descifrando los que lo
necesitan) se recorren enteros y el final del último elemento coincide exactamente con el final del flujo.

## 5. Propiedades del proyecto

Claves del «Props» de la carpeta del proyecto (las mismas en MPP8, 9, 12 y 14 salvo que se indique):

| Clave | Tipo | Significado |
|---:|---|---|
| 37748736 | texto | Empresa |
| 37748737 | texto | Responsable (manager) |
| 37748738 | fecha-hora | **Comienzo del proyecto** |
| 37748739 | fecha-hora | **Fin del proyecto** |
| 37748740 | u16 | Programar desde: 1 = desde el comienzo, 0 = desde el fin |
| 37748741 | texto | Comentarios |
| 37748744 | texto | Título |
| 37748745 | texto | Asunto |
| 37748748 | texto | Autor |
| 37748749 | texto | Palabras clave |
| 37748750 | texto | **Nombre del calendario del proyecto** |
| 37748752 | texto | **Símbolo de moneda** |
| 37748753 | u16 | Posición del símbolo: 0 antes, 1 después, 2 antes con espacio, 3 después con espacio |
| 37748754 | u16 | Decimales de la moneda |
| 37748756 | i32 | **Límite de holgura para tarea crítica**, en días (normalmente 0) |
| 37748757 | u16 | **Unidad de duración por defecto** (código de unidad, documento 03, § 5) |
| 37748758 | u16 | Unidad de trabajo por defecto |
| 37748764 | hora (u16) | Hora de comienzo por defecto (décimas de minuto desde medianoche) |
| 37748765 | i32 | **Minutos por día** (480 = 8 h) |
| 37748766 | i32 | **Minutos por semana** (2400 = 40 h) |
| 37748767 | f64 | Tasa estándar por defecto |
| 37748768 | f64 | Tasa de horas extra por defecto |
| 37748769 | hora (u16) | Hora de fin por defecto |
| 37748773 | u16 | Primer día de la semana: 0 = domingo … 6 = sábado |
| 37748777 | 16 bytes | GUID del proyecto |
| 37748780 | u16 | Mes de inicio del año fiscal |
| 37748805 | fecha-hora | **Fecha de estado** (ausente o «sin fecha» si no se fijó) |
| 37748809 | texto | Categoría |
| 37748810 | texto | Base de hipervínculos |
| 37748898 | binario | Datos de subproyectos (documento 04, § 9) |
| 37753736 | binario | **Horas por defecto de un calendario** (documento 05, § 3) |
| 37753743 | u16 | **Días por mes** (20) |
| 37753747 | texto | Nombre del calendario de la línea base |
| 37753749 | fecha-hora | Fecha en que se guardó la línea base 0 |
| 37753750 … 37753759 | fecha-hora | Fechas de guardado de las líneas base 1 a 10 |
| 37753787 | texto | Código de moneda (USD, PEN…) |
| 37753800 | u16 | Las tareas nuevas se crean en modo manual (MPP14) |
| 131092, 50331668 | binario | **Mapa de campos de tareas** (documento 03, § 1) |
| 131093, 50331669 | binario | Mapa de campos de recursos |
| 131095, 50331671 | binario | Mapa de campos de asignaciones |
| 131094 | binario | Mapa de campos de vínculos (no se necesita) |
| 1048577 | binario | Alias de campos de tarea (solo MPP9; documento 06, § 2) |
| 1048578 | binario | Alias de campos de recurso (solo MPP9) |

Los textos llevan terminador nulo dentro de los datos; un texto vacío equivale a «sin valor». Si «minutos por día»,
«minutos por semana» o «días por mes» faltan o valen 0, se usan 480, 2400 y 20.

Verificación: `dump/c.mpp` → comienzo 2025-11-28 08:00, fin 2026-01-23 18:00, minutos por día 480, por semana 2880,
días por mes 24, unidad 7 (días), moneda «S/», límite crítico 0, calendario «Calendario lunes - viernes», programar
desde = 1. `mpp9task.mpp` → 2006-08-23 08:00 a 2006-08-29 17:00, 480/2400/20, «$», «Standard», título «MPP12 Test».

## 6. Datos variables: «VarMeta» y «Var2Data»

Los datos variables de una tabla son un conjunto de bloques de bytes, cada uno identificado por un par
**(ID único del registro, clave del dato)**. «VarMeta» es el índice; «Var2Data» contiene los bloques.

### 6.1. «VarMeta»

Cabecera de 24 bytes:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Firma `0xFADFADBA` (bytes `BA AD DF FA`). En MPP12/14 se tolera también 0 |
| 4 | 4 | Desconocido (0) |
| 8 | 4 | **Número de entradas** |
| 12 | 8 | Desconocido |
| 20 | 4 | Tamaño de «Var2Data» |

Entradas a partir del offset 24:

**MPP9** (8 bytes por entrada)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 3 | ID único del registro (entero de 24 bits sin signo) |
| 3 | 1 | Clave del dato (0–255) |
| 4 | 4 | Offset del bloque dentro de «Var2Data» |

**MPP12 y MPP14** (12 bytes por entrada)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | ID único del registro |
| 4 | 4 | Offset del bloque dentro de «Var2Data» |
| 8 | 2 | Clave del dato (0–65535) |
| 10 | 2 | Desconocido |

El número de entradas debe acotarse por el tamaño real del flujo. Si el mismo par (ID único, clave) aparece más de una
vez, vale la **última** entrada. El conjunto de ID únicos distintos que aparecen en «VarMeta» se usa más adelante como
«lista de registros con datos variables».

### 6.2. «Var2Data»

En el offset indicado por la entrada hay un `i32` con el **tamaño** del bloque, seguido de los datos. Un offset o un
tamaño que se salgan del flujo equivalen a «dato ausente».

Interpretaciones habituales del bloque: texto UTF-16LE terminado en nulo; texto de 8 bits terminado en nulo (notas en
RTF); `u16`, `i32`, `f64` al principio; o una estructura binaria.

Verificación: en `mpp9task.mpp` el «VarMeta» de tareas mide 1032 bytes = 24 + 126 × 8 y anuncia 126 entradas; en
`mpp12task.mpp`, 1548 = 24 + 127 × 12; en `mpp14task.mpp`, 1764 = 24 + 145 × 12. En los tres, todos los offsets
apuntan a bloques que caben en «Var2Data», cuyo tamaño coincide con el campo del offset 20.

## 7. Datos fijos: «FixedMeta» y «FixedData» (y «Fixed2Meta» / «Fixed2Data»)

«FixedData» es una sucesión de registros; «FixedMeta» dice dónde empieza cada uno y trae bits de estado.

### 7.1. Cabecera de un flujo meta (16 bytes)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Firma `0xFADFADBA` |
| 4 | 4 | Desconocido (0 o 2 en MPP9; 4 en MPP12/14) |
| 8 | 4 | Número de elementos según la cabecera (**no es fiable**, ver abajo) |
| 12 | 4 | Tamaño del flujo de datos correspondiente |

Después van los **elementos meta**, todos del mismo tamaño, que depende de la tabla y la versión:

| Tabla | «FixedMeta» | «Fixed2Meta» MPP12 | «Fixed2Meta» MPP14 |
|---|---:|---:|---:|
| Tareas («TBkndTask») | 47 | 86 | 92 (2010), 93 (2013+); se han visto hasta 96 |
| Recursos («TBkndRsc») | 37 | 49 | 50 o 51 |
| Asignaciones («TBkndAssn») | 34 | 53 | 53 |
| Vínculos («TBkndCons») | 10 | — | — |
| Calendarios («TBkndCal») | 10 | 9 | 9 |
| Listas de valores («TBkndOutlCode») | 10 | 10 | 10 |

**El número real de elementos** es `(tamaño del flujo − 16) / tamaño del elemento` (división entera). El contador de la
cabecera coincide casi siempre en MPP12/14, pero en MPP9 suele ser menor (en `mpp9task.mpp` dice 6 y hay 9 elementos; en
recursos dice 5 y hay 6): hay que usar el número calculado.

Para los «Fixed2Meta» de MPP14, cuyo tamaño de elemento varía, se elige entre los candidatos (92 a 96 para tareas, 50
y 51 para recursos) el que divide exactamente `tamaño − 16` y, si hay varios, el que da tantos elementos como el
«FixedMeta» de la misma tabla.

### 7.2. Elemento de «FixedMeta»

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | **Indicadores** del registro |
| 4 | 4 | **Offset** del registro en «FixedData» |
| 8 | resto | Bits de datos del registro (marcas, hito, tipo de recurso…; documento 04) |

Indicadores observados (tareas, recursos, calendarios):

| Bit | Máscara | Significado |
|---:|---:|---|
| 1 | `0x02` | Registro **eliminado** |
| 2 | `0x04` | Registro **corto**: una fila de cabecera interna o una fila en blanco (tarea nula). Mide 8 bytes en MPP9 y 16 en MPP12/14 |

Los demás bits (bytes 1 y 2 de los indicadores) varían sin significado conocido.

Los **tres primeros** elementos de tareas y recursos (cuatro en calendarios) son filas de cabecera internas: registros
cortos cuyo primer u32 vale `0xFFFF0000`, `0xFFFF0001`, `0xFFFF0002`… No representan datos y se saltan.

Verificación (todas las muestras legibles, tabla de tareas): de 10 231 elementos, todos los que tienen el bit `0x04`
ocupan exactamente 8 bytes (MPP9) o 16 (MPP12/14) hasta el siguiente registro, salvo 20 casos en archivos MPP9
(`bug1.mpp`, `bug2.mpp`, `mpp9task.mpp`, `mpp9relations.mpp`) donde tras el registro corto queda un hueco sin usar; y
ninguno sin ese bit es corto.

### 7.3. Tamaño de un registro de «FixedData»

El tamaño no está escrito en ningún sitio. Reglas para deducirlo:

1. Un registro **corto** (bit `0x04`) mide 8 bytes (MPP9) o 16 (MPP12/14).
2. Un registro **completo** se extiende desde su offset hasta el offset del registro que le sigue físicamente en el
   flujo (el menor offset mayor que el suyo entre todos los elementos meta), o hasta el final del flujo si es el
   último. Normalmente todos los registros completos de una tabla miden lo mismo (por ejemplo, tareas: 264 bytes en
   las muestras `*nulltasks` de MPP9 y MPP12, 206 en MPP14/2010, 202 en MPP14/2013; el tamaño exacto depende de qué
   campos incluye el mapa de campos del archivo).
3. El tamaño **necesario** de un registro completo es el que resulta del mapa de campos: el mayor «offset + tamaño del
   tipo» de los campos situados en ese bloque (documento 03, § 1.3). Un registro más corto que eso está truncado: se
   descarta, salvo en MPP14 (y en MPP12 para la tarea de ID único 0), donde se completa con ceros y se lee igual.
4. Tope de seguridad: ningún registro de tarea se lee más allá de 768 bytes en MPP9/MPP12, ni más allá del tamaño
   necesario en MPP14.
5. Un offset negativo o mayor que el tamaño del flujo: el elemento se ignora.

(Una regla alternativa que da el mismo resultado en casi todos los archivos es medir hasta el offset del elemento
*siguiente en el orden del meta*; falla cuando los offsets no están en orden creciente, lo que ocurre en archivos MPP9
muy editados.)

### 7.4. «Fixed2Meta» y «Fixed2Data»

Tienen la misma organización. El elemento *i* de «Fixed2Meta» corresponde al elemento *i* de «FixedMeta» (mismo
registro), y el registro de «Fixed2Data» al que apunta es el **bloque fijo 1** de ese registro. Los primeros 8 bytes del
elemento de «Fixed2Meta» son también (indicadores, offset); el resto son más bits de datos (documento 04).

Tamaños de registro de «Fixed2Data» observados: asignaciones 48; calendarios 48 (336 bytes para 7 elementos);
tareas 80 (MPP12, 400/5) y 64 (MPP14, 320/5); recursos 40.

### 7.5. Tablas sin cabeceras cortas

- **Asignaciones**: no hay filas de cabecera. En MPP14 los registros de «FixedData» miden 110 bytes y están seguidos;
  en MPP9 y MPP12, 142 bytes. Si el tamaño del flujo no es múltiplo de ese número, hay que guiarse por los offsets
  del meta.
- **Vínculos**: registros de 20 bytes; sin cabeceras.
- **Calendarios**: registros de 12 bytes; las cuatro primeras filas son de cabecera (8 o 16 bytes).

## 8. Resumen del proceso de lectura de un `.mpp` (MPP9/12/14)

1. Abrir el archivo compuesto (documento 01) y leer «\x01CompObj» → versión del archivo y de la aplicación.
2. Leer el «Props» de la raíz → contraseña y código de cifrado.
3. Leer el «Props» del proyecto → propiedades, mapas de campos, horas por defecto.
4. Leer las listas de valores («TBkndOutlCode») y los alias de los campos personalizados (documento 06).
5. Leer calendarios (documento 05).
6. Leer recursos, tareas, vínculos y asignaciones (documento 04), usando el mapa de campos (documento 03).
7. Reordenar y numerar tareas, armar la jerarquía, calcular holgura total y crítica (documentos 04 y 08).
8. Entregar el modelo de salida (documento 12).
