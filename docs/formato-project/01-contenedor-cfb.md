# 01. El contenedor: archivo compuesto (CFB / OLE2) y propiedades del documento

Un `.mpp` es un **archivo compuesto** de Microsoft («Compound File Binary», documentado en [MS-CFB]): un pequeño
sistema de archivos dentro de un archivo, con **carpetas** («storages») y **flujos** («streams»). Aquí se describe lo
que un lector de solo lectura necesita. El resumen del documento (título, autor…) va en dos flujos con el formato de
«conjunto de propiedades» de [MS-OLEPS], descrito al final.

Verificación: las 609 muestras `.mpp` del juego de pruebas son de versión mayor 3 con sectores de 512 bytes y se abren
con las reglas de este documento. La versión 4 (sectores de 4096) se describe según [MS-CFB] y queda **sin verificar
con muestras** de Project.

## 1. Idea general

El archivo se divide en **sectores** de tamaño fijo. El primero no es un sector: es la **cabecera** de 512 bytes. El
sector número *n* empieza en el byte `(n + 1) × tamaño_de_sector`.

Los sectores de un mismo flujo no tienen por qué ser contiguos: forman una **cadena**. La tabla **FAT** dice, para
cada sector, cuál es el siguiente de su cadena. La FAT misma ocupa sectores, y la lista de qué sectores son de FAT se
llama **DIFAT**.

Los flujos pequeños (menores que un umbral, normalmente 4096 bytes) no usan sectores normales: viven dentro de un
flujo contenedor (el **mini flujo**), dividido en **mini sectores** de 64 bytes, con su propia tabla de cadenas (la
**mini FAT**).

El **directorio** es una cadena de sectores normales con entradas de 128 bytes, una por carpeta o flujo.

## 2. Valores especiales de sector

| Valor | Nombre | Significado |
|---|---|---|
| `0xFFFFFFFF` | libre | Sector sin usar; también «no hay» en los punteros del directorio |
| `0xFFFFFFFE` | fin de cadena | Último sector de una cadena |
| `0xFFFFFFFD` | sector de FAT | Ese sector contiene parte de la FAT |
| `0xFFFFFFFC` | sector de DIFAT | Ese sector contiene parte de la DIFAT |
| ≤ `0xFFFFFFFA` | — | Número de sector normal |

Al seguir una cadena, cualquier valor ≥ `0xFFFFFFFC` (o un índice fuera de la FAT) la termina.

## 3. La cabecera (512 bytes)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 8 | Firma: `D0 CF 11 E0 A1 B1 1A E1` |
| 8 | 16 | CLSID (ceros) |
| 24 | 2 | Versión menor (se observa `0x003E`) |
| 26 | 2 | Versión mayor: 3 o 4 |
| 28 | 2 | Marca de orden de bytes: `0xFFFE` (little-endian) |
| 30 | 2 | Exponente del tamaño de sector: 9 (512 bytes, versión 3) o 12 (4096 bytes, versión 4) |
| 32 | 2 | Exponente del tamaño de mini sector: 6 (64 bytes) |
| 34 | 6 | Reservado |
| 40 | 4 | Número de sectores del directorio (0 en versión 3) |
| 44 | 4 | Número de sectores de FAT |
| 48 | 4 | Primer sector del directorio |
| 52 | 4 | Número de transacción (no se usa) |
| 56 | 4 | Umbral de mini flujo: 4096 |
| 60 | 4 | Primer sector de la mini FAT (o fin de cadena si no hay) |
| 64 | 4 | Número de sectores de mini FAT |
| 68 | 4 | Primer sector de DIFAT adicional (o fin de cadena) |
| 72 | 4 | Número de sectores de DIFAT adicionales |
| 76 | 436 | Las primeras 109 entradas de la DIFAT (u32 cada una) |

Un lector debe rechazar el archivo si tiene menos de 512 bytes, si la firma no coincide o si el exponente de sector no
es 9 ni 12. En versión 4 la cabecera ocupa el primer sector entero (4096 bytes; el resto son ceros), así que la regla
«el sector *n* empieza en `(n + 1) × tamaño`» vale igual.

## 4. DIFAT y FAT

1. La DIFAT empieza con las 109 entradas de la cabecera. Cada entrada es el número de un sector que contiene FAT; las
   entradas libres valen `0xFFFFFFFF`.
2. Si hay más de 109 sectores de FAT (archivos de más de unos 6,8 MB con sectores de 512), la lista sigue en la cadena
   de sectores de DIFAT que empieza en el campo del offset 68. Cada sector de DIFAT contiene
   `tamaño_de_sector / 4 − 1` entradas y, en sus **últimos 4 bytes**, el número del siguiente sector de DIFAT (o fin de
   cadena).
3. La FAT es la concatenación, en el orden de la DIFAT, de los sectores listados. Cada sector de FAT aporta
   `tamaño_de_sector / 4` entradas u32. La entrada *i* de la FAT dice cuál es el sector siguiente al sector *i*.

Límites que conviene imponer: no leer más sectores de DIFAT que los que anuncia la cabecera ni que los que caben en el
archivo; descartar las entradas de DIFAT que sobren respecto al «número de sectores de FAT»; ignorar los sectores de FAT
cuyo offset caiga fuera del archivo.

## 5. Leer una cadena de sectores

Para leer un flujo normal que empieza en el sector *s* y mide *t* bytes: se toma el sector *s*, luego `FAT[s]`, luego
`FAT[FAT[s]]`… hasta el fin de cadena, y se concatenan sus contenidos; del resultado se usan los primeros *t* bytes.

- Si la cadena tiene más pasos que entradas la FAT, hay un ciclo: es un archivo dañado.
- Si un sector cae (entero o en parte) fuera del archivo, se toma lo que haya y se corta ahí.
- El último sector del archivo puede estar incompleto (archivos truncados): no es motivo de rechazo.

## 6. El directorio

Es la cadena que empieza en el sector del offset 48 de la cabecera, leída hasta el fin de cadena (su tamaño no está en
ningún sitio en versión 3). Se divide en entradas de **128 bytes**; la número 0 es la **raíz**.

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 64 | Nombre en UTF-16LE, terminado en `0x0000` |
| 64 | 2 | Longitud del nombre **en bytes, incluido el terminador** (0 a 64). Nombre real = primeros `longitud − 2` bytes |
| 66 | 1 | Tipo: 0 sin usar, 1 carpeta, 2 flujo, 5 raíz |
| 67 | 1 | Color en el árbol (0 rojo, 1 negro): no se necesita |
| 68 | 4 | Hermano izquierdo (índice de entrada, o `0xFFFFFFFF`) |
| 72 | 4 | Hermano derecho |
| 76 | 4 | Hijo (solo carpetas y raíz): un elemento cualquiera del árbol de su contenido |
| 80 | 16 | CLSID |
| 96 | 4 | Bits de estado |
| 100 | 8 | Fecha de creación (FILETIME) |
| 108 | 8 | Fecha de modificación (FILETIME) |
| 116 | 4 | Primer sector del flujo (para la raíz: primer sector del mini flujo) |
| 120 | 8 | Tamaño del flujo en bytes (para la raíz: tamaño del mini flujo) |

En versión 3 solo valen los 4 bytes bajos del tamaño (offset 120); los 4 altos pueden traer basura y se ignoran.

**Contenido de una carpeta.** Los elementos de una carpeta forman un árbol binario de búsqueda (rojo-negro) enlazado
con «izquierdo» y «derecho»; la carpeta apunta con «hijo» a su raíz. Para listar el contenido basta recorrer el árbol
entero (hijo, y de cada elemento su izquierdo y su derecho), sin necesidad de comparar nombres. Hay que marcar los
índices ya visitados, porque un archivo dañado puede enlazar en círculo, y descartar los índices fuera del directorio.

**Buscar por nombre.** Los nombres se comparan tal cual (los de Project son fijos y siempre con las mismas mayúsculas;
ver documento 02). Una ruta como «␠␠␠114» / «TBkndTask» / «FixedData» se resuelve carpeta a carpeta desde la raíz.

## 7. Mini flujo y mini FAT

- La **mini FAT** es la cadena normal que empieza en el sector del offset 60 de la cabecera; se interpreta como una
  lista de u32, igual que la FAT pero indexada por mini sector.
- El **mini flujo** es la cadena normal que empieza en el «primer sector» de la entrada raíz y mide lo que dice el
  «tamaño» de la raíz. El mini sector *m* ocupa los bytes `m × 64` a `m × 64 + 63` del mini flujo.
- Un flujo cuyo tamaño es **menor que el umbral** (4096) se lee siguiendo su cadena en la mini FAT y concatenando
  mini sectores; si es igual o mayor, se lee por la FAT normal. (El mini flujo y el directorio se leen siempre por la
  FAT normal, midan lo que midan.)

Un flujo de tamaño 0 no tiene sectores (su «primer sector» es fin de cadena): resultado vacío.

## 8. Los conjuntos de propiedades del resumen ([MS-OLEPS])

En la raíz hay dos flujos con el resumen del documento:

- «\x05SummaryInformation»: título, asunto, autor, palabras clave, comentarios, fechas.
- «\x05DocumentSummaryInformation»: categoría, responsable (manager), empresa.

(El primer carácter del nombre es el de código 5.)

### 8.1. Estructura

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Orden de bytes: `0xFFFE` |
| 2 | 2 | Versión (0 o 1) |
| 4 | 4 | Identificador de sistema |
| 8 | 16 | CLSID |
| 24 | 4 | Número de secciones (1 o 2) |
| 28 | 16 | Identificador de formato (FMTID) de la sección 1 |
| 44 | 4 | Offset de la sección 1 desde el principio del flujo |
| 48 | 20 | (si hay dos) FMTID y offset de la sección 2 |

Solo interesa la **sección 1** (en «DocumentSummaryInformation» la 2 son las propiedades personalizadas del usuario).
Dentro de la sección, con offsets relativos al principio de la sección:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Tamaño de la sección en bytes |
| 4 | 4 | Número de propiedades *n* |
| 8 | 8 × *n* | Pares (identificador de propiedad u32, offset del valor u32 relativo a la sección) |

Cada valor empieza con un u32 cuyo u16 bajo es el **tipo**:

| Tipo | Nombre | Datos tras el tipo |
|---:|---|---|
| 2 | entero de 16 bits | i16 (y 2 de relleno) |
| 3 | entero de 32 bits | i32 |
| 11 | booleano | u16: `0xFFFF` verdadero, 0 falso |
| 30 | cadena de 8 bits | u32 longitud en bytes (incluye el terminador 0) y los bytes, en la página de códigos de la propiedad 1 |
| 31 | cadena Unicode | u32 longitud en caracteres (incluye terminador) y UTF-16LE |
| 64 | fecha FILETIME | u64: intervalos de 100 nanosegundos desde 1601-01-01 00:00 UTC |

La propiedad de identificador **1** es la **página de códigos** de las cadenas de tipo 30 (su valor es de tipo 2):
1252 = Windows occidental (lo normal), 1251 = cirílico, 1200 = UTF-16LE (entonces los bytes de las cadenas de tipo 30
son UTF-16LE), 65001 = UTF-8. El valor viene como entero **con signo** de 16 bits: 65001 aparece como −535. Sin la
propiedad 1 se supone 1252. Como mínimo hay que decodificar 1252 completa (incluido el tramo `0x80`–`0x9F`: €, comillas
tipográficas, rayas), UTF-8 y UTF-16; lo deseable es cubrir también las páginas de un byte 1250 a 1258. Una página
desconocida se trata como 1252.

Observado: de 609 muestras, 608 declaran 1252 y una 1251; `dump/c.mpp` (guardado por Project en un equipo configurado
en UTF-8) declara −535 y su título, con una «í», solo sale bien leyéndolo como UTF-8.

Las cadenas se cortan en el primer carácter nulo.

### 8.2. Propiedades que usa el producto

«SummaryInformation»:

| Id. | Propiedad | Tipo habitual |
|---:|---|---|
| 2 | Título | 30 |
| 3 | Asunto | 30 |
| 4 | Autor | 30 |
| 5 | Palabras clave | 30 |
| 6 | Comentarios | 30 |
| 8 | Último autor | 30 |
| 12 | Fecha de creación | 64 |
| 13 | Fecha del último guardado | 64 |

«DocumentSummaryInformation» (sección 1):

| Id. | Propiedad | Tipo habitual |
|---:|---|---|
| 2 | Categoría | 30 |
| 14 | Responsable (manager) | 30 |
| 15 | Empresa | 30 |

**Fechas.** Un FILETIME 0 significa «sin fecha». Conversión: minutos desde 1970-01-01 =
`valor / 600 000 000 − 11 644 473 600 / 60`. El valor está en UTC; el producto lo muestra tal cual, sin pasarlo a hora
local (el archivo no dice la zona).

**Precedencia con las propiedades internas de Project.** El `.mpp` guarda además título, asunto, autor, comentarios,
responsable y empresa en su bloque de propiedades del proyecto (documento 02, § 5). Regla: se usa el valor del resumen
OLE si existe y no está vacío; si no, el del bloque de propiedades del proyecto.

Verificación: en `dump/c.mpp` el título del resumen («Cronongrama de Ingeniería de facilidades», con la errata
incluida) coincide con la propiedad interna 37748744 del bloque del proyecto; autor «MaxBook»; las propiedades 12 y 13
son FILETIME. Todas las muestras tienen una sola sección en «SummaryInformation».
