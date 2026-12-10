# 07. Project 98 (MPP8)

Los archivos de Project 98 usan el mismo contenedor (documento 01) pero una organización interna distinta: **no hay
mapa de campos**, los registros son de tamaño fijo con offsets conocidos, y los datos de longitud variable están en
bloques encadenados.

Se reconoce por el formato `MSProject.MPP8` en «\x01CompObj» (nombre de aplicación `Microsoft Project 8.0`).

Verificación general: con las reglas de este documento, un lector de prueba reproduce las respuestas de referencia de
las 29 muestras MPP8: 568 tareas (ID, nombre, nivel, comienzo, fin, duración, porcentaje, hito, comienzo y fin de
línea base), sus vínculos, los recursos (cuáles y con qué nombre) y las asignaciones (pares y unidades). Los
calendarios, los campos personalizados, las notas y los costos se documentan según el lector actual y **no** se
comprobaron de forma independiente.

## 1. Árbol

```
raíz
├── «\x01CompObj», «\x05SummaryInformation», «\x05DocumentSummaryInformation»
├── «Props»                     (no se necesita)
├── «␠␠␠1»                      CARPETA DEL PROYECTO
│   ├── «Props»                 propiedades del proyecto
│   ├── «TBkndTask»  → «FixFix␠␠␠0», «FixDeferFix␠␠␠0»
│   ├── «TBkndRsc»   → «FixFix␠␠␠0», «FixDeferFix␠␠␠0»
│   ├── «TBkndAssn»  → «FixFix␠␠␠0», «FixDeferFix␠␠␠0»
│   ├── «TBkndCons»  → «FixFix␠␠␠0»
│   └── «TBkndCal»   → «FixFix␠␠␠0», «FixDeferFix␠␠␠0»
└── «␠␠␠2»                      vistas (no se usa)
```

Los nombres «FixFix␠␠␠0» y «FixDeferFix␠␠␠0» llevan tres espacios antes del cero. No hay contraseña ni cifrado que
tratar en esta versión **(sin verificar)**.

## 2. Propiedades del proyecto («␠␠␠1» / «Props»)

Misma cabecera de 16 bytes que en el documento 02, § 4 (número de elementos como `u16` en el offset 12), pero cada
elemento se mide de otra manera. Cabecera de elemento (12 bytes):

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Valor A |
| 4 | 4 | **Clave** |
| 8 | 4 | Valor B |

El tamaño de los datos que siguen es: A si el **tercer byte de la clave** (el del offset 6 del elemento) vale 64
(`0x40`); en otro caso, B; y si B vale 65 536, el tamaño es 4. Tras los datos hay un byte de relleno si el tamaño es
impar. Se deja de leer si el tamaño no es positivo o no cabe.

Las claves y su significado son los del documento 02, § 5 (comienzo 37748738, fin 37748739, minutos por día 37748765,
minutos por semana 37748766, días por mes 37753743, unidad por defecto 37748757, moneda 37748752, límite de holgura
crítica 37748756, nombre del calendario 37748750, título, autor, etc.).

## 3. «FixFix»: registros de tamaño fijo

El flujo es una sucesión de registros del mismo tamaño, sin índice. Los primeros son cabeceras internas cuyo primer
`i32` es negativo (`0xFFFF0000`, `0xFFFF0001`…): se descartan por la regla «ID único < 1».

| Tabla | Tamaño del registro |
|---|---|
| Tareas | 316 bytes; **366** si el tamaño del flujo no es múltiplo de 316 |
| Recursos | 196 |
| Asignaciones | 204; **238** si el tamaño del flujo no es múltiplo de 204 (o si, siendo múltiplo de ambos, con 204 aparecen registros cuya tarea y recurso no existen) |
| Vínculos | 36 |
| Calendarios | 36 |

Observado: de las 29 muestras, 16 tienen tareas de 316 bytes y 13 de 366.

## 4. «FixDeferFix»: datos de longitud variable

Los textos y demás datos variables están en «FixDeferFix␠␠␠0», en **bloques encadenados**. Un registro de «FixFix» se
refiere a uno de ellos con un `i32` *v*; el offset real dentro de «FixDeferFix» es **−1 − *v*** (un offset resultante
≤ 0 significa «no hay dato»).

En ese offset:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Offset del bloque siguiente, o −1 si este es el único/último |
| 4 | 4 | **Tamaño total** del dato en bytes |
| 8 | 28 | Primeros bytes del dato |

Si hay bloque siguiente, en su offset hay: 4 bytes con el offset del que le sigue (o −1) y 32 bytes de datos. Se
concatena hasta completar el tamaño total (del último bloque se toma solo lo que falta). Hay que limitar el número de
saltos (por ejemplo, al tamaño del flujo dividido por 32) y rechazar tamaños que no quepan.

Interpretaciones: texto UTF-16LE terminado en nulo; texto de 8 bits (notas); o un bloque de **datos extendidos**.

Ejemplo (`DurationTest8.mpp`, tareas): el flujo empieza con 4 bytes `FF FF FF FF`; en el offset 4 está el primer
bloque: siguiente = −1, tamaño = 14, datos «Task 1» en UTF-16LE con su terminador.

### 4.1. Datos extendidos

Un dato de «FixDeferFix» que contiene una lista de (clave → valor):

| Tamaño | Contenido |
|---:|---|
| 4 | Tamaño *t* del valor |
| 4 | Clave (`i32`) |
| *t* | Valor |

repetido hasta el final del dato. Un valor puede ser un número directo (`u16`, `i32`, `f64`, fecha de 4 bytes, importe
de 6 bytes) o, para los textos, un `i32` *v* que remite a otro dato de «FixDeferFix» en el offset −1 − *v*.

## 5. Tipos propios de MPP8

- **Fecha y hora** de 4 bytes, **fecha** de 2 bytes, **hora** de 2 bytes y **códigos de unidad**: como en el
  documento 03, § 3 y § 5.
- **Duración**: `i32` en décimas de minuto con un código de unidad, como en el documento 03, § 4.
- **Importe o trabajo de 6 bytes**: entero sin signo de 48 bits, little-endian, en centésimas: costo = valor / 100;
  trabajo en horas = valor / 100.
- **Porcentaje**: `u16`; válido de 0 a 100.
- **Prioridad**: `u16` de 0 a 9; el valor del modelo es (dato + 1) × 100 (0 → 100 «la más baja», 4 → 500 «media»,
  9 → 1000 «no redistribuir»).

## 6. Tareas (registro de 316 o 366 bytes)

| Offset | Tamaño | Campo |
|---:|---:|---|
| 0 | 4 | ID único |
| 4 | 4 | ID |
| 8 | 1 | Bit 0 encendido: registro no válido, se salta |
| 12 | 1 | Bit 0: **hito** |
| 20 | 4 | **Fin** (y fin temprano) |
| 24 | 4 | Comienzo tardío |
| 48 | 2 | **Nivel de esquema** |
| 68 | 4 | **Duración** |
| 72 | 2 | Unidad de la duración (también de la duración de línea base) |
| 82 | 4 | Duración de línea base |
| 88 | 2 | Tipo de restricción (códigos del documento 03, § 6) |
| 96 | 4 | **Comienzo** (y comienzo temprano) |
| 104 | 4 | Comienzo real |
| 108 | 4 | Fin real |
| 112 | 4 | Comienzo de línea base |
| 116 | 4 | Fin de línea base |
| 120 | 4 | Fecha de restricción |
| 128 | 2 | Prioridad (0–9) |
| 130 | 2 | Porcentaje completado |
| 132 | 2 | Porcentaje de trabajo completado |
| 160 | 4 | Fin tardío |
| 168 | 6 | Trabajo |
| 174 | 6 | Trabajo de línea base |
| 222 | 6 | Costo |
| 228 | 6 | Costo fijo |
| 234 | 6 | Costo real |
| 246 | 6 | Costo de línea base |
| 264 | 4 | → «FixDeferFix»: **nombre** (UTF-16LE) |
| 268 | 3 | Bits de Marca1…20 (ver abajo) |
| 272 | 2 | Indicador de eliminación (ver abajo) |
| 303 | 3 | Máscara de validez de las marcas |
| 312 | 4 | → «FixDeferFix»: datos extendidos de la tarea |
| 362 | 4 | (solo registros de 366) → «FixDeferFix»: bloque auxiliar de notas |

Registros válidos: ID único ≥ 1; bit 0 del byte 8 apagado; y no eliminado. **Eliminado** según el `u16` *e* del offset
272: la tarea está eliminada si `e AND 0xC0` es 0 y `e AND 0x03` no es 0, salvo que *e* valga exactamente `0x0031` o
`0x203D`. (Regla empírica; en las muestras descarta 24 registros y deja exactamente las tareas de la referencia.)

**Marcas**: se toma, byte a byte, el Y lógico de los tres bytes del offset 268 con los tres del offset 303. La
Marca*n* es el bit *n* de ese conjunto de 24 bits (Marca1 = bit 1 del primer byte, Marca7 = bit 7, Marca8 = bit 0 del
segundo byte, … Marca20 = bit 4 del tercero).

**Datos extendidos de la tarea** (claves):

| Clave | Contenido |
|---:|---|
| 104 | EDT (texto, por referencia) |
| 106–115 | Text1 … Text10 (referencia) |
| 116, 118, … 134 | Start1 … Start10 (fecha de 4 bytes): clave 114 + 2*n* |
| 117, 119, … 135 | Finish1 … Finish10: clave 115 + 2*n* |
| 137–146 | Number1 … Number10 (`f64`) |
| 147, 149, … 165 | Duration1 … Duration10 (`i32`): clave 145 + 2*n* |
| 148, 150, … 166 | Unidad de Duration*n* (`u16`): clave 146 + 2*n* |
| 174–183 | Date1 … Date10 (fecha de 4 bytes) |
| 184–203 | Text11 … Text30 (referencia) |
| 204–213 | Number11 … Number20 (`f64`) |
| 236 | Hipervínculo: `i32` que remite a un dato con la estructura del documento 04, § 11 |
| 237–246 | Cost1 … Cost10 (importe de 6 bytes) |
| 247 | **Notas** (texto de 8 bits, por referencia; RTF o texto plano, documento 04, § 10) |

Si no hay clave 247 y el registro es de 366 bytes: el `i32` del offset 362 remite a un bloque auxiliar de al menos 12
bytes cuyo `i32` del offset 8 remite, a su vez, al texto de la nota; solo se acepta si el texto contiene una llave
`{` (es RTF).

Línea base: existe la 0, si tiene comienzo o fin; con su duración (offset 82), trabajo (174) y costo (246).

Lo demás igual que en las otras versiones: todas las tareas son activas y automáticas; no hay tareas nulas en el
flujo (los huecos de ID no se representan); el ID es el del registro; la jerarquía se reconstruye por nivel de esquema
(documento 08, § 5); resumen, holgura total y crítica se calculan (documento 08). La holgura libre no se lee.

## 7. Recursos (registro de 196 bytes)

| Offset | Tamaño | Campo |
|---:|---:|---|
| 0 | 4 | ID único |
| 4 | 4 | ID |
| 8 | 1 | Bit 0 encendido: se salta |
| 24 | 4 | ID único de su calendario (se ignora si no existe ese calendario) |
| 36 | 8 | Tasa estándar (`f64`, por hora) |
| 44 | 8 | Tasa de horas extra (`f64`, por hora) |
| 52 | 4 | Capacidad máxima (`i32` / 100 → porcentaje) |
| 56 | 6 | Trabajo |
| 80 | 6 | Costo por uso |
| 120 | 6 | Costo |
| 156 | 4 | → nombre |
| 160 | 4 | → iniciales |
| 164 | 2 | Distinto de 0: recurso eliminado, se salta |
| 192 | 4 | → datos extendidos |

Válidos: ID único ≥ 1, bit 0 del byte 8 apagado y `u16` del offset 164 igual a 0. Todos son de tipo trabajo (Project
98 no distingue en este registro los de material) **(sin verificar)**.

Datos extendidos del recurso: 61 = grupo (referencia), 63 = correo electrónico (referencia), 64–93 = Text1…Text30
(referencia), 114–133 = Number1…Number20 (`f64`), 169 = notas (texto de 8 bits por referencia).

## 8. Asignaciones (registro de 204 o 238 bytes)

| Offset | Tamaño | Campo |
|---:|---:|---|
| 0 | 4 | ID único |
| 16 | 4 | ID único de la tarea |
| 20 | 4 | ID único del recurso |
| 24 | 4 | Comienzo |
| 28 | 4 | Fin |
| 80 | 2 | Unidades (`u16` / 100 → porcentaje; 10 000 = 100 %) |
| 84 | 6 | Trabajo |
| 96 | 6 | Trabajo real |
| 132 | 6 | Costo |
| 168 | 1 | Vale 2: asignación eliminada, se salta |

Solo valen las asignaciones cuya tarea y cuyo recurso existen, y una sola por par (tarea, recurso).

## 9. Vínculos (registro de 36 bytes)

| Offset | Tamaño | Campo |
|---:|---:|---|
| 12 | 4 | ID único de la predecesora |
| 16 | 4 | ID único de la sucesora |
| 20 | 2 | Tipo: 0 FF, 1 FC, 2 CF, 3 CC |
| 22 | 2 | Unidad de la posposición |
| 24 | 4 | Posposición (`i32`, décimas de minuto) |
| 28 | 4 | Distinto de 0: vínculo eliminado, se salta |

La posposición se convierte con **divisores fijos** (no con las propiedades del proyecto): minutos 10, horas 600,
días 4800, semanas 24 000, meses 96 000, días transcurridos 14 400, semanas transcurridas 100 800, meses transcurridos
432 000. Mismas reglas de descarte que en el documento 04, § 7.

## 10. Calendarios (registro de 36 bytes)

| Offset | Tamaño | Campo |
|---:|---:|---|
| 0 | 4 | ID único (negativo: cabecera, se salta) |
| 4 | 4 | ID único del calendario base (> 0: es derivado) |
| 20 | 4 | → nombre (solo se usa en los calendarios base) |
| 32 | 4 | → datos extendidos |

En los datos extendidos, la clave 8 es un `i32` que remite (−1 − *v*) al **bloque de datos del calendario**:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Número de excepciones *n* |
| 4 | 40 × 7 | Semana tipo: siete registros de día de **40 bytes**, domingo primero |
| 284 | 44 × *n* | Excepciones de 44 bytes |

Registro de día (40 bytes): `u16` en 0 = 1 → «por defecto»; `u16` en 2 = número de tramos; comienzos (`u16`, décimas de
minuto) desde el offset 8, de 2 en 2; duraciones (décimas de minuto, 16 bits bajos de cada `u32`) desde el offset 16, de
4 en 4.

Excepción (44 bytes): fecha inicial (offset 0), fecha final (2), número de tramos (`u16` en 6), comienzos desde el
offset 12, duraciones desde el 20. Sin tramos = no laborable.

Interpretación:

- Día «por defecto»: lunes a viernes laborable de 08:00 a 12:00 y de 13:00 a 17:00; sábado y domingo no laborables.
  El lector actual aplica esto también a los calendarios derivados (lo esperable sería que heredaran del base; **sin
  verificar**).
- Calendario base sin bloque de datos (la referencia de la clave 8 da «no hay dato»): semana estándar. Derivado sin
  bloque: todo heredado.
- Calendario del proyecto, herencia y precedencia: como en el documento 05, § 2 y § 7.
