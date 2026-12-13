# Auditoría: Tareas de Android (0.279, origin/main) frente a PinDesk Windows

Fecha: 2026-12-09. Rama `porte/tareas-android`, desde `2aaac75d`.

Abreviaturas: **A** = `/home/user/pixpin_pro_android/app/src/main/java/com/forge/pixpin/`,
**W** = raíz del repositorio de Windows. `TLTA` = `A/mini/TodasLasTareasActivity.kt`,
`VEN` = `W/apps/pindesk/src/tareas/ventana.rs`.

Estado: **está** (igual o equivalente), **distinto** (existe pero se ve o se comporta de otra
manera), **falta**, **n/a** (exclusivo del teléfono, sin equivalente razonable).

Lo que ya portaron los commits anteriores (`a0d35a83`, `b42550f4`, `ad70080e`, `aaf73429`) llega
hasta Android `3cc1aaa4` en lógica (padre, Programadas, Enviar con aviso, subtareas), pero **la
pantalla sigue siendo la del PC de octubre**: tarjetas cuadradas con foto de fondo y degradado,
columnas con fondo, buscador fijo arriba además de la caja, sin «⋮», sin la chapa de cómo avisa,
subtareas siempre desplegadas. Eso es lo que el dueño ve distinto.

## 1. Pantalla y cabecera

| Función (Android) | Android | Windows | Estado |
|---|---|---|---|
| Título «Tareas» + subtítulo (n pendientes · n listas; buscando, n encontradas) | TLTA:661-667 | VEN:3701-3713 (solo cuenta listas) | distinto: el subtítulo no dice las pendientes |
| Lupa en la cabecera; la búsqueda **sustituye** al campo de apuntar (una sola entrada) | TLTA:669-672, 696-700, 743-771 | VEN:3720-3732 buscador fijo en la barra **y** caja debajo | distinto |
| Campana = Programadas | TLTA:674-676 | VEN:3740-3746 (`Accion::Recordatorios`) | está (menú en vez de pantalla) |
| Conmutador Kanban · Horario (pastilla) | TLTA:871-890 | VEN:3336-3363 | está |
| Teléfono (recordatorio de llamada grabado) | ya no está a la vista (Android `6e5fa0ff`, `5b65b586`): micrófono de la caja + pulsación larga de «Enviar» → «Con mi voz» | igual desde el 11-dic-2026 (ver §11); antes, botón en la barra | está |
| Vacía: «No hay tareas» | TLTA:1514-1521 | VEN:3584-3592 | está |
| Sin resultados + «Vaciar búsqueda» | TLTA:1524-1537 | VEN:4570 `pintar_sin_resultados` | está |
| Agente: filtrar y cambiar de vista por voz/IA | TLTA:174-207 | `W/crates/pindesk-ia/src/tareas.rs` (consultar, apuntar, tachar…) | está (lo global); filtrar la vista abierta: n/a |

## 2. Campo de apuntar (entrada única)

| Función | Android | Windows | Estado |
|---|---|---|---|
| Pista «Nueva tarea en «X»…» con el destino; TalkBack la anuncia | TLTA:786, 793-797 | VEN:4062+ `pintar_caja`, `nombre_del_destino` VEN:1250 | está |
| Chip del padre «↳ Subtarea de «X» ✕» **encima** del campo, pista «Subtarea de «X»…» | TLTA:898, A/mini/PadreDeSubtarea.kt:89 | `pintar_chip_del_padre` (en su fila desde el 11-dic-2026; antes dentro de la caja) | está |
| Dictado | TLTA:808 | `Accion::Dictar`, `lecciones::dictar` | está |
| Enviar redondo con avión; pulsación larga → Recordatorio / Llamada → día y hora | TLTA:825-866 | VEN:4162+, `menu_de_enviar` VEN:1716 (clic derecho, Mayús+Intro) | está |
| Sin reloj en la caja: la hora va en la pulsación larga de «Enviar» | TLTA:888-930 | el reloj y su selector de día y hora se quitan el 11-dic-2026 (§11) | está |
| Intro apunta y deja el foco para la siguiente | TLTA:806 | `tecla` VEN:2385 | está |
| Tarea inteligente (urgencia, #etiqueta, «mañana a las 10») | A/mini/TareaInteligente.kt | `tareas/frase.rs`, `pindesk_frase` | está |
| Lo apuntado va a la tarjeta que se ve; sin tablero, al Inbox; aviso «Añadida a «X»» | TLTA:551-617 | `seguir_destino` VEN:4631, `elegir_destino` VEN:4690 | está (adaptado: la columna del último clic) |
| Imágenes pegadas `[img 01]` | A/mini/ImagenesDeTareas.kt:182 | `Campo` VEN:305-520 | está |

## 3. Tablero Kanban

| Función | Android | Windows | Estado |
|---|---|---|---|
| Una columna por lista, **también las vacías** sin buscar, con «Suelta aquí una tarea» | A/mini/Kanban.kt:35-45, TLTA:1101-1105 | `recargar` VEN:1105-1108 quita las vacías (salvo asignaturas); sin rótulo | falta |
| Columnas de lado con desplazamiento y ajuste a columna | TLTA:1006-1076, Kanban.kt:84-160 | bandas que bajan (`kanban.rs`) | n/a: el propio Android (Kanban.kt:18-22) dice que en el PC lo que no cabe baja a otra banda |
| Columna **limpia**: sin fondo; el destino con filo fino de su color; tinte 0.16 solo bajo una tarjeta arrastrada | TLTA:1078-1095, Kanban.kt:162-170 | VEN:3628-3651 fondo `blanco(0.035)` siempre y acento en el arrastre | distinto |
| Encabezado: barrita de color, nombre en **negrita grande en 2 renglones**, debajo «chat · N pendientes»; «＋» a la derecha; clic abre la lista en su chat | TLTA:1257-1292 | VEN:4729-4890 un renglón «nombre · chat», cuenta a la derecha, papelera y compartir al pasar | distinto |
| Chapa «📞 Te llamará …» de una asignatura, tocar la apaga | TLTA:1241-1252, 1182-1220 | no existe | falta (ver §8) |
| Insignia de chat compartido y la inicial de quien la apuntó | TLTA:1297-1310 | VEN:4840-4875 | está |
| «Hechas (N)» plegado al pie | TLTA:1106-1119 | `pintar_pliegue` VEN:4914 | está |
| Arrastrar una tarjeta a otra columna = «Mover a…» | TLTA:960-1003 | `soltar_tarjeta` VEN:2620 | está |
| Ir a una tarea (desde Programadas u Horario): a la vista y **resaltada 1,6 s con un filo de su color** | TLTA:953-960, 973-980 | `abrir_programada` VEN:1649 solo da el foco | distinto |

## 4. La tarjeta de una tarea (lo más visible)

| Función | Android | Windows | Estado |
|---|---|---|---|
| Tarjeta de cristal con **raya de color de su lista a la izquierda** | TLTA:1344-1352 | cuadrado con degradado de la lista o **foto de fondo**, emoticonos en círculos (VEN:5544-5870) | distinto |
| Casilla arriba a la izquierda; la tarea arriba y sus subtareas debajo a todo lo ancho | TLTA:1353-1365, commit 27673c00 | casilla abajo a la izquierda, subtareas encima de ella | distinto |
| Punto de urgencia (rojo/ámbar) delante del título; título con lo buscado resaltado, tachado si hecha | TLTA:1367-1377 | urgencia como chapita | distinto |
| Fila de chapitas (urgencia, #etiquetas, prioridad de Jev con su porqué) | TLTA:1378-1381, A/mini/ChapitasDeTarea.kt:129 | `chapitas.rs` | está |
| Nota «📝 …» en su renglón, 3 renglones como mucho | TLTA:1382-1387 | metida en el título («· 💬 …», `frase.rs:142-144`) | distinto |
| Miniaturas de 48 en fila; clic la abre | TLTA:1388-1390, 1463-1489 | la primera de fondo, pila detrás y «+N» | distinto |
| «⏰ hoy 10:00», **en rojo si ya pasó** | TLTA:1393-1400 | dentro del título («· ⏰ …») | distinto |
| **Chapa de cómo avisa** («🔔 Tarjeta · hoy 10:00», «📞 Te llamará…», «🪜 Escalonado · …»), clic → elegir nivel | TLTA:1161-1180, 1401-1402 | solo en el menú (VEN:793-806) | falta |
| Edad («hace 3 días») al pie | TLTA:1391-1392, 1403-1410 | abajo a la derecha | está |
| **Botón «⋮»** con su menú | TLTA:1413-1450 | solo clic derecho | falta |
| Menú: Añadir subtarea · Mover a… · Recordar…/Otra hora… · Llamarme… · Cómo avisa… · No recordar · Quitar | TLTA:1416-1448 | VEN:719-823 (Marcar, Editar, Mover solo en el Inbox, Copiar, Añadir subtarea, Pinear, atajos de hora, Fijar pin, Quitar); sin «Llamarme…» | distinto |
| **«Mover a…» en todas las listas** (diálogo con las demás) | TLTA:1424-1427, 1491-1512 | solo lo pendiente del Inbox (`se_reparte` VEN:1157) | distinto |
| Clic en la tarea la elige como padre (resaltada) | TLTA:1355-1362 | `elegir_padre` VEN:4646 | está |
| Las hechas: la misma tarjeta, atenuada | TLTA:1341, 1365 | fila de 44 aparte (`pintar_fila_hecha`) | distinto |

## 5. Subtareas dentro de la tarjeta

| Función | Android | Windows | Estado |
|---|---|---|---|
| Fila de progreso «▸ ▬▬▬ 2/5» de 48 de alto, **plegada de serie**; clic despliega | A/mini/SubtareasDeLaTarjeta.kt:96-117 | siempre desplegadas; «2/5» junto a la casilla (VEN:5745-5758) | distinto |
| Desplegada sola si la tarea (o una subtarea suya) es el padre | SubtareasDeLaTarjeta.kt:93 | — | falta |
| Sangría de 18 con guías por escalón | SubtareasDeLaTarjeta.kt:166-190 | VEN:5380, 5430 | está |
| Casilla, texto en hasta 3 renglones, **«⋮» con Añadir dentro / Subir / Bajar / Quitar** | SubtareasDeLaTarjeta.kt:131-163 | menú solo con clic derecho; texto en 1 renglón | distinto |
| Clic en el renglón la elige como padre | SubtareasDeLaTarjeta.kt:139 | VEN:2844 `Accion::Sub` | está |
| Campo de añadir rápido dentro de la tarjeta | SubtareasDeLaTarjeta.kt:194-228 | la caja de arriba con el padre elegido (Android hace lo mismo desde 72727de9) | está |

## 6. Programadas, recordatorios, llamadas, alarmas

| Función | Android | Windows | Estado |
|---|---|---|---|
| Programadas por días, vencidas arriba en dos renglones, fechas en el idioma | A/mini/TareasProgramadas.kt, RecordatoriosActivity.kt:189-236 | `menu_de_programadas` VEN:1517, `pindesk_proyecto::programadas` | está (menú) |
| Abrir en su tarjeta / cambiar la hora / quitar el aviso | RecordatoriosActivity.kt:217-233 | VEN:1612-1645 | está |
| Niveles de aviso (tarjeta, llamada, escalonado) y su alarma | A/pin/RecordatoriosDeTareas.kt, A/mini/AlarmasDeTareas.kt | `W/apps/pindesk/src/avisos_de_tareas.rs`, `recordatorios.rs` | está |
| «Llamarme…»: hora + nivel llamada de una vez | TLTA:497-501 | falta en el menú | falta |
| Aviso de permiso de alarmas exactas | TLTA:584 | n/a (Windows no pide ese permiso) | n/a |
| Pantalla completa / llamada secreta | A/pin/PantallaCompleta | tarjeta de llamada de `llamada.rs` | está |

## 7. Otros sitios de Tareas

| Función | Android | Windows | Estado |
|---|---|---|---|
| Tarea rápida (icono del lanzador) | A/mini/TareaRapidaActivity.kt | menú rápido `W/apps/pindesk/src/menu_rapido/ventanita.rs`, `pindesk_ui::tarea_rapida`; Flow Launcher | está |
| Tarea del menú rápido con nivel y hora | A/menurapido/TareaDelMenuActivity.kt | `pindesk_ui::tarea_rapida` (ad70080e) | está |
| Widget de tareas en la pantalla de inicio | A/widget/WidgetDeTareas.kt | pines «Lista de un grupo» y «Hoy» (`W/apps/pindesk/src/pines/widget.rs`) | está (adaptado) |
| Exportar (web, PDF, PNG, Markdown) | A/mini/ExportarTareas*.kt | `W/crates/pindesk-proyecto/src/tareas_exportar.rs`, «Compartir» del encabezado | está |
| Tareas quietas | A/mini/TareasQuietas.kt | `pindesk_ui::tareas_quietas` | está |
| Tareas compartidas | A/mini/TareasCompartidas.kt | VEN:1046-1066 | está |
| Vista Horario con las tareas con hora | TLTA:680-692 | `pintar_horario` VEN:3366 | está |
| Asistente (IA) | A/ia/Tareas.kt | `W/crates/pindesk-ia/src/tareas.rs` | está |
| Casillas en el visor de Markdown | A/motormd/TareasDelTexto.kt | `notas_md` del PC | está (otro módulo) |
| Prioridad de Jev | `jev.UrgenciaEnLaApp` | `crate::jev::urgencia` | está |

## 8. Lo que no se porta (n/a) y por qué

- **Columnas de lado con ajuste por gesto** (Kanban.kt:84-160): el mismo Android explica que es la
  adaptación del teléfono a la banda del PC; en una ventana de escritorio se ven varias columnas y
  el destino es aquella en la que se hace clic.
- **Permiso de alarmas exactas, batería, EMUI/Huawei, pantalla completa** (RecordatoriosActivity
  :290-305): no existen en Windows.
- **Widget de pantalla de inicio**: ya adaptado a pines.
- **Llamada de grupo de una asignatura con interruptor** (TLTA:1182-1252): en Windows el horario
  llama antes de cada clase desde `horario.md`; no hay interruptor por grupo que apagar sin tocar
  ese archivo. Queda pendiente (se anota, no se inventa un formato nuevo para `horario.md`).

## 9. Qué se porta en esta rama

1. La tarjeta de Android en el tablero (raya, casilla arriba, punto de urgencia, chapitas, nota,
   miniaturas, hora en rojo si pasó, chapa de cómo avisa, edad, «⋮»), también para las hechas.
2. Subtareas plegadas tras su fila de progreso, desplegadas con el padre, con «⋮» por renglón.
3. Columna limpia, encabezado de dos renglones en negrita, columnas vacías con «Suelta aquí».
4. Lupa en la cabecera y búsqueda en el sitio del campo de apuntar (una sola entrada).
5. Menú de la tarea en el orden de Android, «Mover a…» para todas, «Llamarme…».
6. Resaltado de la tarea a la que se va desde Programadas u Horario.

### Estado al cerrar la rama (9-dic-2026)

Los seis puntos, hechos (`3c6b7108`, `a9558cbc`). Equivalencias de gestos en Windows:
mantener pulsado = botón derecho (o «⋮»); deslizar = arrastrar con el ratón; la lupa también
con Ctrl+F; Esc cierra la lupa vacía; Tab va de la entrada a las tarjetas; Intro en una
tarjeta = «Mover a…»; doble clic = corregir. Los círculos de emoticonos, el velo de foto y la
chapa «+N» de la tarjeta vieja del PC se quitan: Android no los tiene (los emoticonos siguen
en el texto y se buscan con la lupa).

Queda (no entra en esta rama): pulsar el encabezado no abre la lista en su chat (el PC no
tiene esa acción en la ventana de Tareas) y la chapa de llamada por asignatura (ver §8).

## 10. Android 0.280–0.282 (rama `porte/tareas282`, 10-dic-2026)

| Android | Windows | Estado |
|---|---|---|
| Micrófono que transcribe y guarda la grabación (`GrabacionDeTarea`) | El dictado de la caja (`lecciones::dictar::pulsar_conservando`) deja el `.m4a` como adjunto «🎙 Grabación» | portado; cada toma es un adjunto (un `.m4a` no se empalma como los WAV de Android) |
| Adjuntos con clip: foto, archivo (`AdjuntosDeTarea`) | Clip de la caja: galería, archivo o **captura de la pantalla** (oculta Tareas y captura el monitor); `pindesk_proyecto::adjuntos_de_tarea`, `tareas::guardar_adjunto` | portado; mismo nombre de copia `tarea-<ms>-<nn>--<nombre>` |
| Miniatura de un adjunto que no es foto | Recuadro con icono (audio / documento); al pulsarlo, se abre con el programa de Windows | portado |
| «Cómo avisar» en la hoja de la hora (notificación / llamada que lee / llamada con mi voz) | `selector_de_fecha::AvisoDelSelector` y la fila de chips de `hoja_fecha`; nivel 4 = Voz en `pindesk_frase::avisos` | portado; la llamada de Windows (`llamada.rs`) reproduce la grabación con «con mi voz» (`avisos::recado`) |
| Programadas sin botones repetidos | Se quita la pista de «recordatorio de llamada» del pie; «Cambiar la hora…» usa la misma hoja | portado |
| «Como tarea» al compartir a PinDesk | Hoja de Compartir de Windows (`abrir_de_paso`, `modo_de_paso::AlCompartir::Tarea`): tarea del Inbox con lo compartido como adjuntos | portado |
| Grupos de un uso o de varios, «＋ Nuevo grupo», archivado al terminar con respiro y «Deshacer», «Archivados» | `pindesk_proyecto::grupos_de_tareas` (mismo JSON, clave y firma que `GruposDeTareas.kt`), pie del tablero y «⋮» del encabezado | portado; se guarda en `<raiz>/grupos-de-tareas.json` (Android lo guarda en sus preferencias y tampoco viaja) |
| Un solo uso **vacío** también se archiva («“X” vacío: archivado» con «Deshacer»): si tuvo tareas y se quedó sin ninguna (`conTareas`) o si lleva 24 h vacío (`VACIO_MS`, desde que se creó y desde que este aparato lo vio vacío, `vacias`); nunca el grupo elegido en el tablero. Respiro de 0,9 s solo tras un clic; lo que llega sin tocar se repasa ya (Android 0.284, `e7a1a905`) | `grupos_de_tareas::repasar(…, ahora, elegida)`; `Estado::repasar_grupos` con `ultimo_toque` y `elegida_repasada` en `tareas/ventana.rs` | portado; los campos nuevos con los nombres de Kotlin en el mismo JSON |
| Regla del ancho de las tarjetas (margen = máx(28 dp, 6 %), tope 600 dp) | `kanban::una_sola`: cuando la banda lleva una sola columna (una lista o ventana estrecha), centrada con esa medida | portado; con varias columnas sigue el reparto en bandas del PC |
| Ajuste fluido al soltar (muelle, «nunca hacia atrás») | — | n/a: es el desplazamiento de lado del teléfono; en el PC las columnas que no caben bajan a otra banda |
| Deslizar para completar (`DeslizarLateral`) | — | n/a: en el PC arrastrar una tarjeta ya la mueve de lista; se completa con la casilla (clic) |
| Reutilizar lo ya analizado de cada lista (`filasDe` memoizado) | `tareas::filas_de` con memoria acotada (512 documentos) | portado |

## 11. La cabecera y la caja, como en Android (rama `porte/tareas-cabecera`, 11-dic-2026)

El dueño, con la captura de la ventana de Windows: «Quiero que Tareas sea igual que en Android. En
Android no tiene tantos botones como acá: no tiene botón de teléfono, ni el del reloj». Android
mirado en `origin/main` `ff722db2`: `TLTA:709-726` (cabecera), `TLTA:888-930` (campo de apuntar),
`TLTA:941-967` (Enviar), `TLTA:970-988` (conmutador), `A/ui/CabeceraDePantalla.kt`,
`A/mini/RecordatoriosActivity.kt:78-82, 157-158` (Programadas sin «Recordatorio de llamada»).

### Cabecera (de izquierda a derecha)

| Antes (Windows) | Android | Ahora (Windows) |
|---|---|---|
| Título + resumen | ← volver, título + resumen | Título + resumen (la ← de Android es la ✕ de la ventana, a la derecha, y Esc) |
| [Kanban · Horario] (pastilla, elegida en gris) | lupa (solo en Kanban), `IconButton` sin fondo; `SearchOff` con la búsqueda abierta | lupa sin fondo; tachada con la búsqueda abierta (Ctrl+F, Esc igual) |
| lupa (cuadrado con fondo; ✕ azul abierta) | campana `NotificationsActive` → Programadas | campana sin fondo → Programadas |
| reloj/alarma → Programadas | [Kanban · Horario] (pastilla, elegida en el color de acento) | [Kanban · Horario] con la elegida en el acento (Ctrl+K, Ctrl+H igual) |
| teléfono (mantener pulsado: grabar llamada) | — | — |
| ✕ | — | ✕ |

En el Horario, Android lleva la campana y el conmutador; «Domingo» (chip) y «Como texto» (botón
redondo) van en el panel, fuera de la cabecera. Windows igual: la cabecera con la campana y el
conmutador, y «Domingo» y el lápiz de «Como texto» en una fila propia encima del calendario.

### Caja de apuntar (de izquierda a derecha)

| Antes (Windows) | Android | Ahora (Windows) |
|---|---|---|
| «+» y, con padre, el chip **dentro** de la caja | chip del padre en su fila **encima** del campo | chip «↳ Subtarea de «X» ✕» encima de la caja (clave `tareas-padre-chip`); lo de abajo baja lo que mide |
| texto | texto | texto (a 14 del borde; el lápiz solo al corregir con F2) |
| micrófono | clip | clip |
| reloj (selector de día y hora) | micrófono | micrófono |
| clip | Enviar (pulsación larga: hora y «Cómo avisar») | Enviar (clic derecho o Mayús+Intro: hora y «Cómo avisar») |
| Enviar | | |

### Dónde quedó cada función

- **Programadas** (antes el reloj de la cabecera): la campana. Mismo menú.
- **Llamada grabada con tu voz** (antes el teléfono de la cabecera): micrófono de la caja (dicta y
  guarda la grabación) y luego clic derecho en «Enviar» o Mayús+Intro → la hoja de la hora con
  «Cómo avisar» → «Con mi voz». Es el camino de Android desde `5b65b586`; lo grabado va con la
  tarea. Las llamadas grabadas antes con el teléfono siguen en el pie de Programadas («Otros
  avisos») con su «Quitar» (`llamada_directa::proximos`).
- **Poner la hora a lo que se apunta** (antes el reloj de la caja): clic derecho en «Enviar» o
  Mayús+Intro (la hoja de ruedas con atajos y «Cómo avisar»), o escribiéndola («mañana a las 10»,
  la tarea inteligente). A una tarea ya apuntada: «Recordar…» / «Llamarme…» de su «⋮».
- **Domingo / Como texto** del Horario: su fila, encima del calendario.
- Atajos que siguen igual: Ctrl+F (lupa), Esc (cierra la lupa vacía, suelta el padre, cierra la
  ventana), Ctrl+K / Ctrl+H (vista), Intro (apuntar), Mayús+Intro (apuntar con hora), F2, Supr,
  Tab y flechas. Ni el teléfono ni el reloj tenían atajo.

### Anchos y escalas

El título se recorta con el sitio que dejan los botones (`cabecera::pintar_todo`), así que no se
monta en la lupa a ningún ancho; la cuenta está en `la_cabecera_de_tareas_deja_sitio_al_titulo_de_360_a_1600_y_a_cualquier_escala`
y, con la GPU, `la_cabecera_y_la_caja_son_las_de_android_sin_pisarse_a_ningun_ancho` pinta la
ventana a 360, 480, 660, 900, 1200 y 1600 de ancho por 1, 1,5 y 2 de escala y comprueba el orden y
que nada se pise (cabecera, caja y chip).
