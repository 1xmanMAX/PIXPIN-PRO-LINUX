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
| Teléfono (recordatorio de llamada grabado) | en Programadas → «Recordatorio de llamada» (A/mini/RecordatoriosActivity.kt:160) | botón en la barra, VEN:3747-3753, `llamada_directa.rs` | distinto (se queda en la barra: en Windows no hay Grabadora aparte; además sale al pie de Programadas) |
| Vacía: «No hay tareas» | TLTA:1514-1521 | VEN:3584-3592 | está |
| Sin resultados + «Vaciar búsqueda» | TLTA:1524-1537 | VEN:4570 `pintar_sin_resultados` | está |
| Agente: filtrar y cambiar de vista por voz/IA | TLTA:174-207 | `W/crates/pindesk-ia/src/tareas.rs` (consultar, apuntar, tachar…) | está (lo global); filtrar la vista abierta: n/a |

## 2. Campo de apuntar (entrada única)

| Función | Android | Windows | Estado |
|---|---|---|---|
| Pista «Nueva tarea en «X»…» con el destino; TalkBack la anuncia | TLTA:786, 793-797 | VEN:4062+ `pintar_caja`, `nombre_del_destino` VEN:1250 | está |
| Chip del padre «↳ X ✕», pista «Subtarea de «X»…» | TLTA:787, A/mini/PadreDeSubtarea.kt:89 | VEN:4112-4160 | está |
| Dictado | TLTA:808 | `Accion::Dictar`, `lecciones::dictar` | está |
| Enviar redondo con avión; pulsación larga → Recordatorio / Llamada → día y hora | TLTA:825-866 | VEN:4162+, `menu_de_enviar` VEN:1716 (clic derecho, Mayús+Intro) | está |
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
