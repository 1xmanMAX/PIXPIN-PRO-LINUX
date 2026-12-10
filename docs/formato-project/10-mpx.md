# 10. MPX: el formato de texto de Project

MPX es un formato de intercambio de texto que escriben Project 4.0, 95 y 98 (y que Project 2000–2003 aún leen), además
de muchos programas de planificación antiguos. Microsoft publicó su descripción («MPX File Format», versión 4.0).
Aquí se resume lo necesario y, sobre todo, lo que el archivo **no** dice y hay que deducir: el idioma.

## 1. Forma general

- Texto, una **línea por registro**. Fin de línea CR LF (hay que aceptar también solo LF o solo CR). Las líneas vacías
  se ignoran.
- Cada registro es una lista de campos separados por un **delimitador**. El primer campo es el **número de
  registro**, que dice de qué clase es.
- La primera línea es la cabecera: `MPX`, el nombre del programa, la versión del formato y la página de códigos:

  `MPX,Microsoft Project for Windows,4.0,ANSI`

- **El delimitador es el cuarto carácter del archivo** (el que sigue a `MPX`): coma en las versiones inglesas, punto y
  coma en casi todas las demás (`MPX;Microsoft Project for Windows;4,0;ANSI`). Si ese carácter es una letra, un
  dígito, una comilla o un fin de línea, el archivo no es un MPX válido.
- Puede empezar con una marca BOM de UTF-8, que se salta.

**Codificación.** El cuarto campo de la cabecera dice `ANSI` (Windows-1252 en Europa occidental), `437`, `850` o `MAC`.
Regla práctica: si dice `ANSI`, se lee como Windows-1252; si dice otra cosa y el archivo entero es UTF-8 válido, como
UTF-8; en los demás casos, como Windows-1252.

**Comillas.** Un campo que contiene el delimitador (o comillas) va entre comillas dobles; dentro, una comilla se
escribe duplicada (`""`). Las comillas solo tienen ese papel si son el **primer carácter del campo**. El fin de línea
termina el registro aunque haya una comilla sin cerrar. Si tras la comilla de cierre hay más caracteres antes del
siguiente delimitador, se añaden al campo. Un delimitador al final de la línea no añade un campo vacío.

**Saltos de línea dentro de un texto** (notas, comentarios): se representan con el carácter de código 127 (`0x7F`),
que hay que convertir en salto de línea.

## 2. Registros

| N.º | Registro | Campos (tras el número), en orden |
|---:|---|---|
| 10 | Moneda | símbolo; posición del símbolo (0 después, 1 antes, 2 después con espacio, 3 antes con espacio); decimales; separador de miles; separador decimal |
| 11 | Valores por defecto | unidad de duración por defecto; tipo de duración; unidad de trabajo por defecto; **horas por día**; **horas por semana**; tasa estándar por defecto; tasa de horas extra por defecto; … |
| 12 | Fecha y hora | **orden de la fecha** (0 = mes-día-año, 1 = día-mes-año, 2 = año-mes-día); formato de hora (0 = 12 h, 1 = 24 h); hora de comienzo por defecto en minutos; **separador de fecha**; **separador de hora**; texto de AM; texto de PM; formato de fecha; … |
| 20 | Calendario base | nombre; siete indicadores, de **domingo a sábado**: 1 = laborable, 0 = no laborable |
| 25 | Horas de un día del calendario base anterior | día (1 = domingo … 7 = sábado); desde 1; hasta 1; desde 2; hasta 2; desde 3; hasta 3 |
| 26 | Excepción del calendario base anterior | fecha inicial; fecha final; 1 = laborable / 0 = no laborable; desde 1; hasta 1; desde 2; hasta 2; desde 3; hasta 3 |
| 30 | Cabecera del proyecto | **título**; **empresa**; **responsable**; **nombre del calendario**; **comienzo**; **fin**; programar desde; fecha actual; **comentarios**; costo; costo previsto; costo real; trabajo; trabajo previsto; trabajo real; % trabajo; duración; duración prevista; duración real; % completado; comienzo previsto; fin previsto; comienzo real; fin real; variación de comienzo; variación de fin; **asunto**; **autor**; palabras clave |
| 40 | Definición de la tabla de recursos por **nombres** de columna (en el idioma del archivo) | no se usa |
| 41 | Definición de la tabla de recursos por **números** de campo | la lista de números de campo (§ 4) de los registros 50 que siguen |
| 50 | Recurso | los valores, en el orden del registro 41 |
| 51 | Notas del recurso anterior | texto |
| 55 | Calendario del recurso anterior | nombre del **calendario base**; siete indicadores domingo a sábado: 1 laborable, 0 no laborable, **2 = por defecto (heredado)** |
| 56 | Horas de un día del calendario de recurso | como el 25 |
| 57 | Excepción del calendario de recurso | como el 26 |
| 60 | Definición de la tabla de tareas por nombres | no se usa |
| 61 | Definición de la tabla de tareas por números de campo | lista de números de campo (§ 5) |
| 70 | Tarea | los valores, en el orden del registro 61 |
| 71 | Notas de la tarea anterior | texto |
| 72 | Datos de tarea repetitiva | no se usa |
| 75 | Asignación de un recurso a la tarea anterior | **ID del recurso**; **unidades**; **trabajo**; trabajo previsto; **trabajo real**; trabajo de horas extra; **costo**; costo previsto; costo real; **comienzo**; **fin**; retraso; **ID único del recurso** |
| 76 | Asignación de grupo de trabajo | no se usa |
| 80, 81 | Nombres de proyecto, vínculos DDE/OLE | no se usan |

Reglas de secuencia:

- Los registros 25 y 26 se aplican al último calendario base (registro 20) leído; los 56 y 57, al último calendario de
  recurso (55); el 55 y el 51, al último recurso (50); los 71 y 75, a la última tarea (70).
- Solo cuenta el **primer** registro 41 y el primer 61 (algunos programas los repiten).
- Un registro 70 o 50 puede traer menos valores que su definición: los que faltan no tienen valor. Un número de campo
  −1 en la definición termina la lista. Un valor vacío es «sin valor».
- Los registros de número desconocido se ignoran.

Valores por defecto si faltan los registros 10–12: los del idioma (§ 6); horas por día 8, por semana 40 (el modelo usa
minutos: × 60); días por mes 20.

## 3. Tipos de valor

Todos dependen de los registros 10, 11 y 12 y del idioma.

- **Número**: con el separador decimal y de miles del registro 10. Se ignoran el símbolo de moneda y los espacios al
  principio, y cualquier texto que siga al número. `(5)` significa −5.
- **Importe**: un número con el símbolo de moneda delante o detrás (`£3526.25`, `1.511,25 €`). **No** está
  multiplicado por 100.
- **Porcentaje**: número seguido de `%` (`50%`).
- **Unidades** (asignaciones, capacidad máxima): número donde 1 = 100 % (`0.5` = 50 %). Se multiplica por 100 para el
  modelo.
- **Duración / trabajo**: número seguido de la abreviatura de la unidad en el idioma del archivo (`50d`, `200h`,
  `2,5 t`, `0ft`). Sin unidad: días. Las unidades «transcurridas» llevan su prefijo (`ed`, `eh` en inglés).
- **Tasa**: importe, barra y unidad (`£10.00/h`). Sin barra, por hora. El modelo quiere el importe **por hora**: se
  divide por las horas que vale la unidad (un día = horas por día del registro 11, etc.).
- **Fecha y hora**: en el orden y con los separadores del registro 12. Puede llevar delante el nombre abreviado del
  día de la semana (`Tue 07/01/03`, `Di 07.01.03`), que se ignora; el mes puede venir en letras (completo o abreviado,
  en el idioma del archivo o en inglés); la hora, si viene, va al final (`07/01/03 08:00`, `8:00 AM`). Años de dos
  cifras: se sitúan en la ventana de 80 años hacia atrás y 20 hacia delante respecto a hoy. El texto de «sin fecha» es
  la palabra NA del idioma (§ 6).
- **Hora**: `hh:mm` con el separador del registro 12, opcionalmente con el texto de AM/PM. `00:00` como fin de un
  tramo significa medianoche del final del día.
- **Sí/No**: las palabras del idioma (§ 6). Regla práctica: es «no» si coincide con la palabra de «no»; cualquier otro
  texto es «sí».
- **Listas de vínculos** (campos 70 y 74 de tarea): varios elementos separados por el **delimitador del archivo**
  (por eso el campo va entre comillas). Cada elemento: número de la predecesora, opcionalmente el tipo en dos letras
  (en el idioma del archivo) y opcionalmente la posposición con signo: `12`, `12FS`, `12SS+2d`, `14FF-1d`. Sin tipo:
  fin-comienzo; sin posposición: 0 días.

## 4. Campos de recurso (registro 41 → 50)

| N.º | Campo | N.º | Campo |
|---:|---|---:|---|
| 1 | **Nombre** | 30 | **Costo** |
| 2 | **Iniciales** | 31 | Costo previsto |
| 3 | **Grupo** | 32 | Costo real |
| 4 | Código | 33 | Costo restante |
| 5–9 | **Text1 … Text5** | 34 | Variación de costo |
| 10 | Notas | 40 | **ID** |
| 11 | **Correo electrónico** | 41 | **Capacidad máxima** (1 = 100 %) |
| 20 | **Trabajo** | 42 | **Tasa estándar** |
| 21 | Trabajo previsto | 43 | **Tasa de horas extra** |
| 22 | Trabajo real | 44 | **Costo por uso** |
| 23 | Trabajo restante | 45 | Acumulación (palabra del idioma) |
| 24 | Trabajo de horas extra | 46 | Sobreasignado |
| 25 | Variación de trabajo | 47 | Pico |
| 26 | % trabajo completado | 48 | Calendario base |
| | | 49 | **ID único** |

Si el recurso no trae ID único, vale su ID. Todos los recursos de MPX son de tipo trabajo.

## 5. Campos de tarea (registro 61 → 70)

| N.º | Campo | N.º | Campo |
|---:|---|---:|---|
| 1 | **Nombre** | 60–65 | **Start1, Finish1, Start2, Finish2, Start3, Finish3** |
| 2 | **EDT** | 66, 67 | Variación de comienzo, de fin |
| 3 | **Nivel de esquema** | 68 | **Fecha de restricción** |
| 4–13 | **Text1 … Text10** | 69 | Reanudar |
| 14 | Notas | 70 | **Predecesoras** (por ID) |
| 15 | Contacto | 71 | Sucesoras (por ID) |
| 16 | Grupo de recursos | 72, 73 | Nombres, iniciales de los recursos |
| 20 | **Trabajo** | 74 | **Predecesoras por ID único** |
| 21 | **Trabajo previsto** (línea base) | 75 | Sucesoras por ID único |
| 22 | Trabajo real | 80 | Duración fija |
| 23 | Trabajo restante | 81 | **Hito** |
| 24 | Variación de trabajo | 82 | **Crítica** |
| 25 | **% trabajo completado** | 83 | Marcada |
| 30 | **Costo** | 84 | Resumir en la barra |
| 31 | **Costo previsto** (línea base) | 85–88 | CPTP, CPTR, VP, VC |
| 32 | **Costo real** | 90 | **ID** |
| 33 | Costo restante | 91 | **Tipo de restricción** (texto del idioma) |
| 34 | Variación de costo | 92 | Retraso |
| 35 | **Costo fijo** | 93 | **Holgura libre** |
| 36–38 | **Cost1 … Cost3** | 94 | **Holgura total** |
| 40 | **Duración** | 95 | **Prioridad** (texto del idioma) |
| 41 | **Duración prevista** (línea base) | 96 | Archivo de subproyecto |
| 42 | Duración real | 97 | Proyecto |
| 43 | Duración restante | 98 | **ID único** |
| 44 | **% completado** | 99 | **Número de esquema** |
| 45 | Variación de duración | 110–119 | **Flag1 … Flag10** |
| 46–48 | **Duration1 … Duration3** | 120 | Resumen |
| 50 | **Comienzo** | 121–123 | Objetos, campos vinculados, ocultar barra |
| 51 | **Fin** | 125 | Creada |
| 52 | **Comienzo temprano** | 126–129 | **Start4, Finish4, Start5, Finish5** |
| 53 | **Fin temprano** | 135, 136 | Confirmada, actualización necesaria |
| 54 | **Comienzo tardío** | 140–144 | **Number1 … Number5** |
| 55 | **Fin tardío** | 145–147 | Detener, reanudar no antes del, reanudar |
| 56 | **Comienzo previsto** (línea base) | 150, 151 | (observados en archivos reales; sin uso) |
| 57 | **Fin previsto** (línea base) | | |
| 58 | **Comienzo real** | | |
| 59 | **Fin real** | | |

En negrita, los que usa el producto. Reglas:

- **Prioridad**: la posición de la palabra en la lista del idioma (§ 6), de 0 a 9, se convierte en (posición + 1) × 100
  (la más baja = 100, media = 500, «no redistribuir» = 1000). Palabra desconocida: 500.
- **Tipo de restricción**: la posición de la frase en la lista del idioma da el código 0–7 del documento 03, § 6.
  Desconocida: 0.
- **ID** ausente: el mayor ID visto hasta entonces + 1. **ID único** ausente: igual al ID.
- **Comienzo/fin** ausentes: se usan el comienzo y fin tempranos (pasa en archivos de SureTrak y otros).
- **Hito** con duración distinta de cero: no se considera hito.
- **Línea base**: los campos 21, 31, 41, 56 y 57 forman la línea base 0, si alguno tiene valor.
- La jerarquía se arma con el nivel de esquema en orden de ID (documento 08, § 5); en MPX las tareas de primer nivel
  no tienen madre aunque exista una tarea 0.

## 6. Idiomas

El archivo **no declara su idioma**. Las palabras (sí/no, NA, unidades, tipos de vínculo, prioridades, restricciones)
y, si faltan los registros 10 y 12, los separadores, dependen de él. Método: intentar la lectura completa con cada
idioma conocido, contando los valores que no se pueden interpretar (una fecha que no cuadra, una unidad desconocida,
un tipo de vínculo desconocido); quedarse con el primer idioma que lea sin errores o, si ninguno, con el de menos
errores. Orden de prueba: inglés, alemán, francés, italiano, portugués, sueco, chino, español, ruso.

Las comparaciones de palabras deben ignorar mayúsculas y minúsculas.

### 6.1. Valores generales por idioma

| Idioma | Delimitador habitual | NA | Sí | No | Moneda | Miles | Decimal | Sep. fecha | Orden fecha | Hora |
|---|---|---|---|---|---|---|---|---|---|---|
| Inglés | `,` | NA | Yes | No | $ | `,` | `.` | `/` | día-mes-año | 12 h |
| Alemán | `;` | NV | Ja | Nein | € | `.` | `,` | `.` | día-mes-año | 24 h |
| Español | `,` | NA | Sí | No | $ | `.` | `,` | `/` | día-mes-año | 24 h |
| Francés | `;` | NC | Oui | Non | $ | `.` | `,` | `/` | día-mes-año | 24 h |
| Italiano | `;` | NA | Si | No | $ | `.` | `,` | `/` | día-mes-año | 24 h |
| Portugués | `;` | NA | Sim | Não | $ | `.` | `,` | `/` | día-mes-año | 24 h |
| Ruso | `;` | недоступно | Да | Нет | $ | `.` | `,` | `/` | día-mes-año | 24 h |
| Sueco | `;` | NA | Ja | Nej | kr | espacio | `,` | `-` | año-mes-día | 24 h |
| Chino | `;` | NA | 是 | 否 | $ | `.` | `,` | `/` | día-mes-año | 24 h |

El separador de hora es `:` y los textos de AM/PM son `am`/`pm` en todos. Estos valores solo se usan si el archivo no
trae los registros 10 y 12 (casi siempre los trae, y entonces mandan ellos).

### 6.2. Abreviaturas de unidades de tiempo

Orden de columnas: minuto, hora, día, semana, mes, año, porcentaje; las transcurridas llevan el prefijo indicado.

| Idioma | min | hora | día | semana | mes | año | % | Transcurridas |
|---|---|---|---|---|---|---|---|---|
| Inglés | m, mins | h, hours | d, days | w, wk, weeks | mon, months | y, years | % | em, eh, ed, ew, emon, ey, e% |
| Alemán | m | h | t | w | mon | y | % | fm, fh, ft, fw, fmon, fy, f% |
| Español | m | h | d | s | ms | a | % | em, eh, ed, es, ems, ea, e% |
| Francés | m | h | j | s | ms | a | % | me, he, je, se, mse, (año: sin dato), e% |
| Italiano | r | o | g | s | m | a | % | tr, to, tg, ts, tm, ta, t% |
| Portugués | m | h | d | s | mes | a | % | em, eh, ed, es, emes, ea, e% |
| Ruso | минута | час | день | неделя | месяц | год | % | каждую минуту, каждый час, каждый день, каждую неделю, каждый месяц, каждый год, каждый % |
| Sueco | m | t | d | w | mon | y | % | em, eh, ed, ew, emon, ey, e% |
| Chino | m | h | d | w | mon | y | % | em, eh, ed, ew, emon, ey, e% |

### 6.3. Tipos de vínculo (dos letras)

| Idioma | Fin-fin | Fin-comienzo | Comienzo-fin | Comienzo-comienzo |
|---|---|---|---|---|
| Inglés, italiano, sueco, chino | FF | FS | SF | SS |
| Alemán | EE | EA | AE | AA |
| Español | FF | FC | CF | CC |
| Francés | FF | FD | DF | DD |
| Portugués | TT | TI | IT | II |
| Ruso | КК | КН | НК | НН |

### 6.4. Prioridades (de la más baja a «no redistribuir»; posiciones 0 a 9)

| Idioma | Lista |
|---|---|
| Inglés, sueco, chino | Lowest; Very Low; Lower; Low; Medium; High; Higher; Very High; Highest; Do Not Level |
| Alemán | Am niedrigsten; Sehr niedrig; Niedriger; Niedrig; Mittel; Hoch; Höher; Sehr hoch; Am höchsten; Nicht abgleichen |
| Español | Mínima; Muy Baja; Más Baja; Baja; Media; Alta; Más Alta; Muy Alta; Máxima; No Redistribuir |
| Francés | Le Plus Bas; Très Bas; Plus Bas; Bas; Moyen; Elevé; Plus Elevé; Très Elevé; Le Plus Elevé; Ne Pas Niveler |
| Italiano | Il minimo; Molto Basso; Piu' Basso; Basso; Medio; Alto; Piu' Alto; Molto Alto; Il maggiore; Non livellare |
| Portugués | Muito Baixa; Muito Baixo; Lower; Baixo; Média; Alta; Higher; Muito Alta; Altíssimo; Não Nivelar |
| Ruso | Самый низкий; Очень низкий; Низкий; Ниже среднего; Средний; Выше среднего; Высокий; Очень высокий; Наивысший; Без приоритета |

### 6.5. Tipos de restricción (códigos 0 a 7, en este orden)

| Idioma | Lista |
|---|---|
| Inglés, sueco | As Soon As Possible; As Late As Possible; Must Start On; Must Finish On; Start No Earlier Than; Start No Later Than; Finish No Earlier Than; Finish No Later Than |
| Alemán | So früh wie möglich; So spät wie möglich; Muss anfangen am; Muss enden am; Anfang nicht früher als; Anfang nicht später als; Ende nicht früher als; Ende nicht später als |
| Español | Lo antes posible; Lo más tarde posible; Debe comenzar el; Debe finalizar el; No comenzar antes del; No comenzar después del; No finalizar antes del; No finalizar después del |
| Francés | Dès Que Possible; Le Plus Tard Possible; Doit Commencer Le; Doit Finir Le; Début Au Plus Tôt Le; Début Au Plus Tard Le; Fin Au Plus Tôt Le; Fin Au Plus Tard Le |
| Italiano | Appena Possibile; Piu' Tardi Possibile; Deve Cominciare il; Deve Finire il; Non iniziare prima di; Non iniziare piu' tardi di; Finire non prima; Finire entro |
| Portugués | O Mais Breve Possível; O Mais Tarde Possível; Deve Iniciar Em; Deve Terminar Em; Não Iniciar Antes De; Não Iniciar Depois De; Não Terminar Antes De; Não Terminar Depois De |
| Ruso | Как можно раньше; Как можно позже; Должен начаться; Должен закончиться; Начаться не раньше; Начаться не позже; Закончиться не раньше; Закончиться не позже |
| Chino | 越早越好; 越晚越好; 必须开始于; 必须完成于; 不得早于...开始; 不得晚于...开始; 不得早于...完成; 不得晚于...完成 |

### 6.6. Acumulación (campo 45 de recurso): al comienzo, al fin, prorrateo

Inglés y sueco: Start, End, Prorated. Alemán: Anfang, Ende, Anteilig. Español: Comienzo, Fin, Prorrateo. Francés:
Début, Fin, Proportion. Italiano: Inizio, Fine, Proporzione. Portugués: Inicio, Fim. Ruso: Начало, Конец,
Повседневный. Chino: 开始, 结束, 按比例.

Advertencia: estas tablas se recopilaron de archivos MPX reales de cada idioma y **solo las de inglés y alemán están
comprobadas con muestras** (`legacy/sample.mpx` y `sample.de.mpx`). Varias (portugués, sueco, chino) conservan
palabras en inglés donde no se disponía de la traducción. El lector debe aceptar siempre, además de las del idioma en
prueba, las palabras en inglés.

### 6.7. Nombres de mes

Para fechas con el mes en letras hay que reconocer los doce nombres (completos, o abreviados a tres o más letras, con
o sin punto) en el idioma del archivo y en inglés: inglés (January…), alemán (Januar, Februar, März…), español
(enero…), francés (janvier, février…), italiano (gennaio…), portugués (janeiro…), sueco (januari…), ruso (января…).

## 7. Después de leer

- **Vínculos**: las listas del campo 70 se refieren a tareas por **ID**; las del 74, por **ID único**. Se resuelven
  al final, cuando ya se conocen todas las tareas. Si hay ambos campos, basta uno (preferible el 74). Los elementos
  que apuntan a tareas inexistentes se descartan.
- **Asignaciones**: el recurso se busca por su ID único (último campo del registro 75) y, si no, por su ID (primer
  campo). Sin recurso encontrado: asignación sin recurso. El ID único de la asignación es su número de orden (1, 2…).
- **Calendarios**: los ID únicos son el número de orden de aparición (1, 2…). Un calendario de recurso deriva del
  calendario base nombrado en su registro 55; si no se encuentra, o si tiene días «por defecto» y no tiene base,
  deriva del calendario del proyecto; se nombra como su recurso. Un día laborable sin registro de horas (25/56) usa
  08:00–12:00 y 13:00–17:00. El calendario del proyecto es el nombrado en el registro 30; si no existe, «Standard»; si
  no, el primero; y si el archivo no trae ninguno, se crea uno estándar (lunes a viernes).
- **Crítica**: si la tabla de tareas incluye el campo 82, vale lo que diga. Si no, una tarea es crítica cuando no tiene
  fin real, su % completado no es 100 y su holgura total (campo 94; a falta de él, la diferencia entre comienzo tardío
  y comienzo temprano) es ≤ 0.
- **Resumen**: se recalcula (tiene subtareas).
- **Comentarios del proyecto**: campo 9 del registro 30.

## 8. Ejemplos reales

Inglés (`legacy/sample.mpx`):

```
MPX,Microsoft Project for Windows,4.0,ANSI
10,£,1,2,",",.
11,2,0,1,8.00,40.00,£0.00/h,£0.00/h,1,1
12,1,1,480,/,:,,,9,1
20,Standard,0,1,1,1,1,1,0
25,2,08:00,12:00,13:00,17:00
41,1,2,20,30,40,41,42,43,44,45,49
50,First Resource,FR,200h,£2015.00,1,1,£10.00/h,£20.00/h,£30.00,Prorated,1
55,Standard,2,2,2,2,2,2,2
61,1,2,3,20,30,33,40,44,50,51,52,53,54,55,68,70,80,81,82,84,90,91,93,94,95,98,120,125
70,First Task,1,1,500h,£3526.25,£3526.25,50d,0%,Tue 07/01/03,Tue 18/03/03,…,No,No,Yes,Yes,1,As Soon As Possible,0d,0d,Medium,1,Yes,Tue 07/01/03
71,Test Task Notes
75,1,0.5,200h,0h,0h,0h,£2015.00,£0.00,£0.00,Tue 07/01/03,Mon 17/03/03,0d,1
```

Lectura: delimitador coma; moneda «£» antes del importe, 2 decimales, miles con coma (el campo va entre comillas
porque es el delimitador) y decimal con punto; 8 horas por día y 40 por semana; fechas día/mes/año con `/`; el
recurso «First Resource» cuesta 10 £/h; la tarea «First Task» tiene EDT 1, nivel 1, 500 h de trabajo, 50 días, del
2003-01-07 al 2003-03-18, es crítica, ID 1, «lo antes posible», prioridad media (500), ID único 1; su asignación es
al recurso de ID 1 al 50 % con 200 h.

Alemán (`sample.de.mpx`), los mismos datos:

```
MPX;Microsoft Project for Windows;4,0;ANSI
10;£;1;2;.;,
12;1;1;480;.;:;;;9
70;1;1;First Task;50t;Nein;1;50t;;Di 07.01.03;Di 18.03.03;…;So früh wie möglich;…
75;1;0,5;200h;200h;0h;0h;£2015,00;£2015,00;£0,00;Di 07.01.03;Mo 17.03.03;0t;1
```

Delimitador punto y coma; decimal con coma; fechas con punto; «50t» = 50 Tage (días); «Nein» = no; «0ft» = 0 días
transcurridos; «NV» = sin valor.
