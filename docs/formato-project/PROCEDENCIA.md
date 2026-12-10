# Procedencia de esta especificación

## Para qué existe

El lector de archivos de Project que PinDesk usa hoy (`librerias/lector-project`) se escribió estudiando y portando
MPXJ (Jon Iles y colaboradores, LGPL-2.1) y por eso se distribuye como librería aparte bajo esa licencia. Esta
especificación es la primera mitad de una reescritura en «sala limpia»: **un equipo documenta los formatos como
hechos**; otro equipo, que no lee MPXJ ni el lector actual, escribe código nuevo solo a partir de estos documentos.

## Declaración

Los documentos de esta carpeta contienen **hechos sobre formatos de archivo** —estructuras, desplazamientos,
identificadores, codificaciones, unidades, reglas de interpretación y resultados observados en archivos de muestra—
expresados con palabras, tablas y diagramas propios.

**No contienen código fuente** de MPXJ ni del lector actual, **ni seudocódigo** que reproduzca sus funciones paso a
paso, **ni nombres de identificadores** tomados de su código. Los únicos nombres técnicos que aparecen son los del
propio formato: nombres de carpetas y flujos dentro de los archivos (`TBkndTask`, `FixedMeta`, `Var2Data`…), nombres
de elementos XML del esquema de Microsoft, números de registro y de campo de MPX, nombres de tablas y columnas de la
base de datos de Primavera, y nombres de campos de Project en inglés tal como los muestra el programa.

Las tablas numéricas (identificadores de campo, ubicaciones por defecto, índices de alias, claves de propiedades) y
las listas de palabras por idioma de MPX son datos de hecho.

**Salvedad sobre los rótulos del anexo A.** La columna «Campo» del anexo A se generó mecánicamente a partir de la
lista de campos que el lector actual heredó de MPXJ, pasando sus rótulos a la forma «Palabra Palabra». Para la gran
mayoría son los nombres de los campos de Project en inglés (Name, Duration, Baseline1 Start, Text1…); unos pocos
campos internos que Project no muestra al usuario llevan un rótulo descriptivo acuñado por MPXJ (por ejemplo «Parent
Task Unique ID», «Subproject Tasks UniqueID Offset», «Enterprise Data», «Actual Duration Units», «Outline Code1
Index»). Son etiquetas de datos, no código, pero si se quiere una separación aún más estricta basta con sustituirlos
por los nombres de la enumeración `PjField` de Microsoft o por el número de ID, que es lo único que el formato
contiene. La columna «Tipo» usa nombres propios de esta especificación.

Los bloques de texto con tipografía de código que aparecen en los documentos son **fragmentos literales de archivos de
muestra** o diagramas del árbol de carpetas, no programas.

## Quién puede leer qué

- El equipo que **implementa** puede leer esta carpeta (`docs/formato-project/`) y la documentación pública de
  Microsoft y Oracle. No debe abrir `librerias/lector-project/` ni el código de MPXJ.
- Las herramientas de comprobación que el equipo documentador escribió para verificar la especificación (un lector de
  prueba en un lenguaje de guiones, fuera del repositorio) **no se entregan** y no forman parte de esta carpeta.

## Fuentes de cada parte

Clave de fuentes:

- **[MS]** Documentación publicada por Microsoft: [MS-CFB] (Compound File Binary File Format), [MS-OLEPS] (Property
  Set Data Structures), el esquema XML de MSPDI (`mspdi_pj12.xsd` y sus anotaciones), la descripción «MPX File Format»
  (versión 4.0) y las enumeraciones del modelo de objetos de Project (`PjField`, `PjConstraint`, `PjTaskLinkType`…).
- **[ORA]** Documentación publicada por Oracle sobre Primavera P6: esquema de la base de datos y guía de
  importación/exportación XER.
- **[LA]** Estudio del lector actual de PinDesk (`librerias/lector-project/crates/lector-project/src`), que a su vez
  deriva del estudio de MPXJ.
- **[MPXJ]** Consulta directa del código de MPXJ para aclarar un dato que el lector actual no recogía o recogía mal.
- **[OBS]** Observación directa de archivos de muestra, byte a byte, con herramientas propias: el juego de pruebas
  público de MPXJ (`junit/data`) y dos `.mpp` de PinDesk (`dump/c.mpp`, `dump/ptari.mpp`).
- **[REF]** Resultados de ejecutar la implementación de referencia (MPXJ 16.11) sobre las muestras, usados solo como
  «respuestas conocidas» con las que comparar.

| Documento | Contenido | Fuentes |
|---|---|---|
| 00 | Índice, convenciones, glosario, detección de formato | Redacción propia; [LA] para la regla de detección |
| 01 | Archivo compuesto y conjuntos de propiedades | [MS] ([MS-CFB], [MS-OLEPS]); [OBS] para versiones, páginas de códigos y propiedades presentes |
| 02 | Árbol de carpetas, CompObj, contraseña y cifrado, bloques de propiedades, datos variables y fijos | [LA] como punto de partida; [OBS] para todas las estructuras, tamaños, cabeceras y recuentos. **Propio de esta especificación** (no está en [LA] ni en [MPXJ]): el significado del bit `0x04` de los indicadores del meta (registro corto) y la regla de longitud de registro por offsets ordenados |
| 03 | Mapa de campos, tipos, fechas, duraciones, unidades | [LA]; [MPXJ] para la tabla correcta de identificadores de asignación y las claves de propiedades; [MS] (`PjField`) para la naturaleza de los identificadores; [OBS] para el formato de las entradas del mapa, la variación de ubicaciones y las comprobaciones de valores |
| 04 | Tareas, recursos, asignaciones, vínculos, jerarquía, notas, hipervínculos | [LA]; [OBS]. **Propio**: selección de registros por indicadores del meta; clave de posición como real de doble precisión y regla de numeración; uso del campo «Parent Task Unique ID» para la jerarquía; uso del campo «Subproject Tasks Unique ID Offset» para reconocer proyectos insertados; estructura de cuatro textos del hipervínculo; Marca10 de recurso en MPP14/2010 |
| 05 | Calendarios, excepciones, periodicidad, semanas laborales | [LA]; [MS] (MSPDI, para el significado de los parámetros de periodicidad); [OBS] para la correspondencia campo a campo con MSPDI y la autocomprobación del despliegue contra la fecha final guardada. **Propio**: el bit de calendario eliminado |
| 06 | Campos personalizados, alias, listas de valores, códigos de esquema | [LA]; [OBS] |
| 07 | Project 98 | [LA]; [OBS] para tareas, vínculos, recursos y asignaciones |
| 08 | Reglas de cálculo | [LA] (holgura total, crítica, conversión de unidades); [OBS]/[REF] para su comprobación. **Propio**: constatación de que la EDT casi nunca está guardada |
| 09 | MSPDI | [MS] (esquema); [LA] para las conversiones y las tolerancias; [OBS] |
| 10 | MPX | [MS] (descripción del formato); [LA] para las reglas prácticas y las tablas por idioma (que proceden de datos de localización recopilados por MPXJ); [OBS] para los ejemplos en inglés y alemán |
| 11 | XER | [ORA] (tablas y columnas); [LA] para las reglas de derivación; [OBS] para los ejemplos |
| 12 | Modelo de salida | Lectura de `modelo.rs`, `cronograma.rs` y `CronogramaMpp.kt`, descritos con palabras |
| 13 | Plan de pruebas | Redacción propia; [OBS]; [REF] |
| Anexo A | Identificadores de campo y ubicaciones por defecto | Generado por guion desde las tablas de datos de [LA], corregidas con [MPXJ] en las asignaciones, y contrastado con [OBS] (marcas ✓/✗) |
| Anexo B | Respuestas conocidas | Generado por guion desde [REF]; la sección de `dump/c.mpp`, desde [OBS] |

## Cómo se verificó

Para comprobar que la especificación basta para leer archivos reales, el equipo documentador escribió, **a partir del
texto de la especificación**, un lector de comprobación en un lenguaje de guiones y lo ejecutó contra todas las
muestras, comparando con [REF]. Las cifras están en el documento 13, § 7. En resumen:

- **Verificado con ese lector** (MPP9/12/14, 579 archivos; MPP8, 29 archivos): contenedor; bloques de propiedades;
  datos variables y fijos; mapa de campos; fechas, duraciones y unidades; nombre, ID, nivel, madre, comienzo, fin,
  duración, porcentaje, hito, marcas, EDT, resumen, crítica y línea base 0 de las tareas; tareas nulas y eliminadas;
  numeración; vínculos y posposición; recursos, su tipo y sus marcas; asignaciones y unidades; calendarios (semana
  tipo, herencia, excepciones, periodicidad); alias; textos y números personalizados; listas de valores de Project
  2010 y 2013; cifrado de MPP9.
- **Verificado por observación puntual** (un archivo o pocos): resumen del documento; hipervínculo; nota RTF; campos de
  empresa de MPP9; subproyectos; ejemplos de MSPDI, MPX y XER.
- **Sin verificar** (marcado así en cada sitio): archivos compuestos de versión 4; plantillas `.mpt`; cifrado en
  MPP12/14; semanas laborales con vigencia; listas de valores y códigos de esquema de MPP9; tareas externas; bit de
  duración estimada; calendarios, campos personalizados, notas y costos de MPP8; precedencia entre excepciones
  solapadas; conversión de posposiciones con jornada distinta de 8 horas; tablas de palabras de MPX salvo inglés y
  alemán; y, en conjunto, MSPDI, MPX y XER, que no se comprobaron con un lector independiente sino por lectura de
  ejemplos (el lector actual sí coincide con la referencia en ellos).
