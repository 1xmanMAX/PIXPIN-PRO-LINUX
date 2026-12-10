# 12. El modelo de salida: qué espera el producto

Todos los formatos se leen hacia **un mismo conjunto de datos**. Este documento describe esos datos y sus
convenciones con palabras; cómo se organicen en el código es decisión de quien implemente. Al final se describe el
resumen que consume hoy la aplicación de Android para dibujar el cronograma.

## 1. Convenciones generales

- **Fechas y horas**: fecha de calendario más hora del día, con precisión de **minutos**, **sin zona horaria** (es la
  hora local del proyecto, tal como la muestra Project). Como texto se escriben `AAAA-MM-DDThh:mm` (y las fechas solas,
  `AAAA-MM-DD`).
- **«Sin valor»** es distinto de cero o de cadena vacía: un dato que el archivo no trae se entrega como ausente. Los
  textos vacíos se entregan como ausentes.
- **Identificadores**: toda referencia entre elementos (madre, predecesora, calendario, tarea y recurso de una
  asignación) se hace por **ID único**, nunca por ID.
- **Duraciones**: un valor real y una **unidad**. Unidades posibles: minutos, horas, días, semanas, meses, años,
  porcentaje, y las siete «transcurridas» correspondientes. El lector conserva la unidad del archivo; no normaliza.
- **Porcentajes**: de 0 a 100 (50 = 50 %).
- **Unidades de asignación y capacidad máxima**: en porcentaje, 100 = una persona a tiempo completo.
- **Costos**: en unidades de moneda (no en centésimas).
- **Tasas**: importe **por hora**, cualquiera que sea la unidad en que el archivo las muestre.
- **Horas del día**: minutos desde medianoche; el fin de un tramo puede ser 1440 (medianoche del final del día). Un
  tramo es [desde, hasta).
- **Días de la semana**: las semanas se entregan de **lunes a domingo**.

## 2. Contenido

### 2.1. Propiedades del proyecto

| Dato | Notas |
|---|---|
| Título, asunto, autor, empresa, responsable, comentarios | Textos opcionales |
| Comienzo y fin del proyecto | |
| Fecha de estado | Opcional |
| Fecha de creación y de último guardado | Opcionales |
| Minutos por día, minutos por semana, días por mes | Siempre presentes (480, 2400, 20 si el archivo no los da) |
| Símbolo de moneda | Opcional |
| Calendario del proyecto | ID único de uno de los calendarios entregados; opcional |
| Origen | Texto que dice qué se leyó: «MSP 8», «MSP 9», «MSP 12», «MSP 14», «MSPDI», «MPX», «P6 XER» |
| Versión de Project | La de la aplicación que guardó el archivo, si se sabe (8, 9, 12, 14, 15, 16; en MSPDI, `SaveVersion`) |

### 2.2. Tareas

Lista **en orden de ID** (el orden de la tabla de Project). Incluye la tarea de resumen del proyecto (ID 0, ID único
0) cuando el archivo la trae, y las tareas nulas.

| Dato | Notas |
|---|---|
| ID único | Obligatorio |
| ID | |
| Nombre | Cadena (vacía si no tiene) |
| EDT | Texto; generada si el archivo no la trae (documento 08, § 5.4) |
| Número de esquema | Texto `1.2.3` |
| Nivel de esquema | 0 = tarea de resumen del proyecto; 1 = primer nivel |
| Madre | ID único de la tarea resumen que la contiene. **Ausente en las tareas de primer nivel** (aunque exista la tarea 0) y en la tarea 0 |
| Comienzo, fin | |
| Duración | Valor + unidad |
| Trabajo | Valor + unidad (horas en `.mpp` y XER) |
| Comienzo real, fin real | |
| Comienzo temprano, fin temprano, comienzo tardío, fin tardío | |
| % completado, % de trabajo completado | 0–100 |
| Hito | Sí/no |
| Resumen | Sí/no (tiene subtareas, o es un proyecto insertado, o un elemento de EDT de P6) |
| Crítica | Sí/no (documento 08, § 4, o lo que diga el formato) |
| Activa | Sí/no; verdadero salvo tareas inactivas de Project 2010+ |
| Manual | Sí/no; programada manualmente (Project 2010+) |
| Nula | Sí/no; fila en blanco. Una tarea nula solo tiene ID único e ID |
| Holgura total, holgura libre | Valor + unidad |
| Costo, costo real, costo fijo | |
| Restricción | Una de las ocho (documento 03, § 6) |
| Fecha de restricción, fecha límite | |
| Prioridad | 0–1000 (500 = media) |
| Calendario | ID único de su calendario propio; ausente si usa el del proyecto |
| Notas | **Texto plano** (sin RTF ni HTML) |
| Hipervínculo | Texto |
| Líneas base | Lista de hasta 11, cada una con número (0–10), comienzo, fin, duración, trabajo y costo; solo las que tienen algún dato |
| Campos personalizados | Lista de (nombre del campo, valor); solo los que tienen valor |
| Predecesoras | Lista de vínculos **cuya sucesora es esta tarea** |

Un **vínculo** tiene: ID único de la predecesora, ID único de la sucesora, tipo (FC, CC, FF, CF) y posposición
(valor + unidad; negativa = adelanto; puede ser un porcentaje).

Un **campo personalizado** se identifica por el nombre interno de Project en inglés seguido del número, sin espacios:
«Text1»…«Text30», «Number1»…«Number20», «Date1»…«Date10», «Start1»…«Start10», «Finish1»…«Finish10», «Cost1»…«Cost10»,
«Duration1»…«Duration10», «Flag1»…«Flag20», «OutlineCode1»…«OutlineCode10». Su valor es de uno de estos tipos: texto,
número, fecha y hora, sí/no, costo o duración. En XER el nombre es el del campo de usuario de P6.

### 2.3. Recursos

| Dato | Notas |
|---|---|
| ID único, ID, nombre | |
| Tipo | Trabajo, material o costo |
| Iniciales, grupo, correo electrónico, etiqueta de material | Textos opcionales |
| Capacidad máxima | Porcentaje |
| Tasa estándar, tasa de horas extra | Por hora |
| Costo por uso, costo | |
| Trabajo | Valor + unidad |
| Calendario | ID único de su calendario (derivado), si lo tiene |
| Notas | Texto plano |
| Campos personalizados | Como en las tareas |

No se entrega el recurso interno sin nombre de ID único 0 de los `.mpp`.

### 2.4. Asignaciones

ID único; ID único de la tarea; ID único del recurso (o la indicación «sin recurso»); unidades (porcentaje); trabajo;
trabajo real; costo; comienzo; fin.

### 2.5. Calendarios

| Dato | Notas |
|---|---|
| ID único, nombre | |
| Base | ID único del calendario del que hereda; ausente en los calendarios base |
| Semana tipo | Siete días (lunes a domingo), cada uno **laborable** (con sus tramos horarios), **no laborable** o **heredado** |
| Excepciones | Lista de: nombre opcional, fecha inicial y final (inclusive), si es laborable, sus tramos, y una marca «periódica». Las excepciones periódicas se entregan **ya desplegadas**, una por fecha, con la marca encendida |
| Semanas laborales | Lista de: nombre opcional, fecha inicial y final de vigencia (opcionales), y siete días con la misma forma que la semana tipo |

Cuando varias excepciones del archivo cubren una misma fecha, solo debe entregarse la que manda (documento 05, § 7),
de modo que el consumidor pueda quedarse con la primera que encuentre.

### 2.6. Alias de campos

Lista de (entidad, campo, alias): entidad «tarea», «recurso» o «asignacion»; campo con el nombre interno de § 2.2;
alias, el texto del usuario.

## 3. Operaciones que el producto pide al modelo

**Duración en días.** Para presentar una duración o una holgura en días:

| Unidad | Días |
|---|---|
| minutos | valor / minutos por día |
| horas | valor × 60 / minutos por día |
| días | valor |
| semanas | valor × minutos por semana / minutos por día |
| meses | valor × días por mes |
| años | valor × días por mes × 12 |
| minutos transcurridos | valor / 1440 |
| horas transcurridas | valor / 24 |
| días transcurridos | valor |
| semanas transcurridas | valor × 7 |
| meses transcurridos | valor × 30 |
| años transcurridos | valor × 365 |
| porcentajes | 0 |

(Minutos por día y por semana y días por mes del proyecto, con un mínimo de 1 para no dividir por cero. Las unidades
transcurridas dan días de calendario.)

**¿Es laborable esta fecha?** Dado un calendario (o, si no se indica, el del proyecto): si la fecha cae en una
excepción, lo que diga la excepción; si no, si cae en la vigencia de una semana laboral, el día de esa semana; si no,
el día de la semana tipo; un día «heredado» se consulta en el calendario base, y así sucesivamente (con tope de
pasos). Sin calendario, o agotada la herencia sin respuesta: laborable de lunes a viernes.

## 4. Errores

El lector distingue, al menos, estos motivos de fallo, cada uno con un mensaje en español para el usuario:

| Motivo | Cuándo |
|---|---|
| Formato desconocido | No es ninguno de los formatos admitidos |
| Archivo cortado | Faltan datos imprescindibles |
| Archivo dañado | Una estructura no cuadra (se dice cuál) |
| Versión no soportada | Project 4.x/95, o un formato de Project no previsto (se dice cuál) |
| Con contraseña | El `.mpp` tiene contraseña de lectura |
| XML mal formado | O con DTD o entidades externas, que no se admiten |
| Sin tareas | El archivo se lee pero no trae ninguna tarea (lo decide el producto, no el lector, salvo en XER) |

El lector nunca debe terminar el programa por un archivo malo.

## 5. El resumen para el visor de cronogramas (Android)

La aplicación no usa el modelo completo: recibe un resumen ya calculado, en JSON, con esta forma y estas reglas.

Objeto raíz:

| Clave | Contenido |
|---|---|
| `titulo` | El título del proyecto; si está vacío, el nombre de la tarea de nivel 0; si tampoco, nulo (la aplicación pone entonces el nombre del archivo) |
| `origen` | El texto de origen de § 2.1 |
| `tareas` | Lista de tareas visibles |
| `libres` | Lista de fechas (`AAAA-MM-DD`) **no laborables** del calendario del proyecto, o nulo si el proyecto no tiene calendario |

**Tareas visibles**: todas menos las de nivel 0 (la tarea de resumen del proyecto) y las nulas, en orden de ID. De
cada una:

| Clave | Contenido |
|---|---|
| `uid` | ID único |
| `id` | ID |
| `codigo` | La EDT; si está vacía, el ID |
| `nombre` | Nombre |
| `nivel` | Nivel de esquema **menos 1** (0 = primer nivel) |
| `inicio`, `fin` | `AAAA-MM-DDThh:mm` o nulo |
| `dias` | Duración en días (§ 3) o nulo |
| `avance` | % completado o nulo |
| `hito`, `resumen`, `critica` | Booleanos |
| `pred` | Texto de predecesoras al estilo de Project: el **ID** (no el ID único) de cada predecesora, seguido de un espacio y el tipo si no es FC, separadas por coma y espacio: `5, 6 CC`. Una predecesora que no está en el archivo se escribe `?`. Para resolver el ID se consideran todas las tareas, también la 0 |
| `holgura` | Holgura total en días (§ 3) o nulo |
| `costo` | Costo si es mayor que 0; si no, nulo |
| `vinculos` | Lista de pares [ID único de la predecesora, tipo] («FC», «CC», «FF», «CF»), solo de predecesoras existentes; sirve para dibujar las flechas |

**Días no laborables** (`libres`): se toma el intervalo que va de 7 días antes del menor comienzo a 7 días después del
mayor fin de las tareas visibles (como mucho 4000 días) y se listan las fechas de ese intervalo que no son laborables
según el calendario del proyecto (§ 3). Si ninguna tarea visible tiene fechas, la lista es nula.

Los números no finitos se entregan como nulos.

En la aplicación, cada tarea se identifica por su `uid` (como texto); un resumen sin tareas visibles se trata como
«el archivo no trae tareas»; y los mensajes de error del lector se muestran al usuario, con uno específico para la
contraseña.

## 6. Diferencias de unidad entre formatos (el modelo las conserva)

| Dato | `.mpp` | MSPDI | MPX | XER |
|---|---|---|---|---|
| Duración | La unidad de la tarea | La de `DurationFormat` | La escrita | Horas |
| Trabajo | Horas | La de `DurationFormat` (tarea) u horas (asignación) | La escrita | Horas |
| Holgura total | La unidad de la duración (calculada) | Minutos | La escrita | Horas |
| Holgura libre | La unidad de la duración | Minutos | La escrita | Horas |
| Posposición | La del vínculo | La de `LagFormat` | La escrita | Horas |
