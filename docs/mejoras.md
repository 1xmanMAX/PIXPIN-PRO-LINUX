# Lista de mejoras de PinDesk para Windows (25-dic-2026, sobre la 0.25.34)

Sale de leer el código, no de usar la app en un Windows de verdad: el fallo o el trabajo de más está en el código, pero
**cuánto se nota hay que medirlo**. Los números no cambian: para pedir algo, basta con decir «haz la 1, la 2 y la 5».

- **Trabajo**: P = pequeño, M = medio, G = grande.
- **Riesgo**: de romper algo al cambiarlo.
- **✔** = comprobado dos veces en el código. Sin marca = leído una vez.
- Al terminar un punto se marca `[x]` con la versión.

## A. No perder nada (lo primero)

- [x] (0.25.35) **1. ✔ Borrar mensajes sin riesgo.** Si la papelera falla (disco lleno), el adjunto se borra para siempre y nadie avisa. Además, el chat se reescribe sin asegurarlo en el disco: un apagón justo entonces puede dañarlo. Arreglo: primero a la papelera, después quitar; si falla, no borrar y avisar; usar `cuaderno::quitar`. Lo mismo con las filas de las bases. Trabajo M, riesgo bajo. `apps/pindesk/src/ventana_chat.rs:26596-26677`, `crates/pindesk-almacen/src/colecciones.rs:593`
- [x] (0.25.35) **2. ✔ Lo dibujado en un pin no se pierde si falla el guardado.** Hoy sale de la memoria antes de estar escrito. Arreglo: guardar primero; si falla, seguir anotando y avisar. Trabajo P, riesgo medio-bajo. `apps/pindesk/src/pines.rs:2064`
- [x] (0.25.35) **3. ✔ Avisar si no se guarda lo anotado en planos, páginas web y hojas de cálculo.** PDF y Word ya avisan y reintentan; estos solo lo apuntan en el registro. Trabajo P-M, riesgo bajo. `plano_cad/anotar.rs:857`, `visor_html/riel.rs:2524`, `visor_hoja/capa.rs:238`, `marcos_doc.rs:171`
- [x] (0.25.35) **4. ✔ Avisar si no se guardan los ajustes.** Hoy se vuelve a lo de antes sin decir nada. Trabajo P, riesgo bajo. `ventana_ajustes.rs:5968`
- [x] (0.25.35) **5. Deshacer al borrar una lista de tareas entera.** Una tarea suelta sí se puede deshacer; la lista, que es lo más grave, no, y también se va del móvil. El código para reponerla ya existe en el chat. Trabajo P-M, riesgo medio. `tareas.rs:554`, `tareas/ventana.rs:3914`

## B. Que nada falle en silencio

- [x] (0.25.35) **6. ✔ Decir qué archivos no entraron al chat.** Si de 5 entran 3, nadie lo dice. Igual al enviar una nota, pegar o crear un lienzo. Trabajo P, riesgo bajo. `ventana_chat.rs:15379`, `:4318`, `:6359`, `:2138`, `:2213`
- [x] (0.25.35) **7. ✔ Copiar una captura siempre.** Si otro programa tiene cogido el portapapeles en ese instante, no se copia y al pegar sale lo anterior. Leer reintenta 5 veces; escribir, ninguna. Trabajo P, riesgo bajo. `crates/pindesk-codec/src/portapapeles.rs:190`
- [x] (0.25.35) **8. ✔ Avisar de un atajo ocupado por otro programa.** Ahora «capturar no funciona» sin explicación. El texto del aviso ya existe, traducido y sin usar. Trabajo P, riesgo bajo. `main.rs:1150`, `:1580`
- [x] (0.25.35) **9. Decir por qué no se imprimió.** Pasa en los visores: Ctrl+P sin impresora y no ocurre nada. Trabajo P, riesgo bajo. `plano_cad.rs:967`, `lector_pdf.rs:4420`, `visor_html/riel.rs:2983`, `visor_hoja/marcos.rs:376`, `modelo_bim.rs:532`, `marco_imprimir.rs:59`
- [x] (0.25.35) **10. Decir algo al tocar un archivo que no está en este PC** o que Windows no sabe abrir. Hoy, clic y silencio. Trabajo P, riesgo bajo. `ventana_chat.rs:16577`, `:16676`

## C. Más fluida al usarla

- [x] (0.25.36) **11. ✔ La lista de chats lee el disco cada vez que se pinta, si hay chats compartidos.** Relee los datos de todos los proyectos por cada fila compartida a la vista. Arreglo: usar lo que ya está en memoria. Trabajo P, riesgo bajo. `ventana_chat.rs:9376`, `sincronizar/nube.rs:335`
- [x] (0.25.36) **12. ✔ El icono de sincronizar repinta la ventana entera unas 30 veces por segundo mientras gira.** Arreglo: repintar solo el icono. Lo mismo con los GIF. Trabajo P (icono) y M (GIF), riesgo bajo. `ventana_chat.rs:6905`, `:6953` **Hecho el icono; los GIF siguen pendientes.**
- [x] (0.25.36) **13. ✔ Mover el ratón repinta entera la ventana en las bases, la galería, la línea de tiempo, «Buscar», la Comunidad, el panel de la bandeja y compartir.** En Tareas ya está resuelto: copiar esa solución. Trabajo P por ventana, M en las bases; riesgo bajo. `mesa.rs:732`, `galeria_capturas.rs:1014`, `timeline/ventana.rs:980`, `buscar_todo.rs:742`, `comunidad.rs:1106`, `centro_bandeja.rs:1095`, `compartir/ventana.rs:359`
- [ ] **14. Abrir un chat grande más rápido.** Lee el mismo fichero hasta 5 veces antes de enseñarlo. Arreglo: leerlo una vez y dejar la limpieza para después. Trabajo M, riesgo medio. `ventana_chat.rs:14127`
- [ ] **15. ✔ Adjuntar un vídeo o un PDF grande sin parar el chat.** Hoy la ventana se queda quieta hasta copiarlo y lo carga entero en memoria. Arreglo: copiar por detrás con «copiando…». Trabajo M-G, riesgo medio. `ventana_chat.rs:15379`, `:14395`
- [ ] **16. ✔ Guardar un GIF o un MP4 sin parar los pines, los atajos y la bandeja.** Trabajo M, riesgo medio. `main.rs:2751`, `:2765`
- [ ] **17. Que el pin salga al instante tras capturar.** Antes se comprime la imagen, y se copia entera otra vez. Quitar la copia es P y riesgo bajo; guardar por detrás, M y riesgo medio. `pines.rs:1079`, `crates/pindesk-codec/src/imagen.rs:348`
- [x] (0.25.36) **18. ✔ Editar una celda de una base sin tirón.** Cada cambio lee toda la papelera de la app. Arreglo: leerla solo al deshacer o restaurar. Trabajo P-M, riesgo bajo. `crates/pindesk-almacen/src/colecciones.rs:377`
- [ ] **19. Tareas: no releer todos los chats en cada cambio**, solo los que cambiaron. Trabajo M, riesgo bajo-medio. `tareas.rs:392`
- [ ] **20. No rehacer el chat cuando no hay nada nuevo.** Trabajo M, riesgo medio. `ventana_chat.rs:1523`
- [x] (0.25.36) **21. ✔ «Buscar en PinDesk»: no releer la carpeta de capturas en cada repintado.** Trabajo P, riesgo bajo. `buscar_todo.rs:605`
- [x] (0.25.36) **22. PDF muy anotado: no leer dos veces cada dibujo.** Trabajo P, riesgo bajo. `lector_pdf.rs:2136`, `lector_pdf/al_dia.rs:69`
- [ ] **23. «Canciones» sin espera**: abrir ya y llenar por detrás. Trabajo P-M, riesgo bajo. `ventana_chat.rs:19237`
- [x] (0.25.36) **24. Estudiar clase: no copiar toda la transcripción en cada fotograma.** Trabajo P, riesgo bajo. `estudiar_clase.rs:3890`
- [ ] **25. Croquis 3D enormes: guardar fuera de la ventana.** Ya está suavizado; solo se nota en los muy grandes. Trabajo M-G, riesgo medio-alto. `crates/pindesk-cad/src/ventana3d/edicion.rs:454`

## D. Arranca antes y gasta menos

- [x] (0.25.36) **26. ✔ Preparar los textos una sola vez.** Cada ventana vuelve a montar unos 13.700 textos. Se hacen juntas tres cosas en el mismo fichero: compartirlos, cargar el idioma de reserva solo si hace falta y llevarlos comprimidos (unos 4 MB menos de programa, medido con gzip). Trabajo P, riesgo bajo. `crates/pindesk-store/src/idioma.rs:235`, `crates/pindesk-store/build.rs:38`
- [x] (0.25.36) **27. ✔ Dormir de verdad en la bandeja.** Se despiertan sin parar el lector de notas (10 veces por segundo), la pestaña del borde (2,5 por segundo) y el horario (cada 5 s); menos, la galería y el OCR. Trabajo P cada uno, riesgo bajo. `notas_md/mod.rs:281`, `bandeja_temporal/pestana.rs:380`, `horario.rs:1274`, `galeria_capturas.rs:538`, `leer_en_voz.rs:573`, `crates/pindesk-ocr/src/indra.rs:480` **La pestaña no duerme del todo**: con el equipo quieto mira cada 1,5 s (5 s con la sesión bloqueada), porque Windows no avisa de que se arrastra algo cerca.
- [ ] **28. El vigía de cuelgues despierta el chat cada segundo.** Preguntar menos si no hay captura en marcha. Trabajo P, riesgo medio (es el que devuelve la pantalla si una captura se cuelga). `crates/pindesk-shell/src/vigia.rs:56`
- [x] (0.25.36) **29. La pestaña de la bandeja, después del chat al arrancar.** Trabajo P, riesgo bajo. `main.rs:1263`
- [ ] **30. Hasta dos navegadores internos abiertos toda la sesión**, aunque no abras ninguna nota. Arreglo: dormirlos y cerrarlos si falta memoria. Trabajo P-M, riesgo bajo. `main.rs:1016`, `crates/pindesk-web/src/lib.rs:722`
- [ ] **31. No cargar la tarjeta gráfica dos veces al arrancar.** Medir antes. Trabajo P-M, riesgo bajo-medio. `main.rs:940`, `:1228`
- [ ] **32. Programa más pequeño** (76 MB; los recursos son unos 10, el resto código). Medir y compilar para tamaño lo que no necesita velocidad. Trabajo P para probar, M para afinar; riesgo bajo. `Cargo.toml:103`
- [ ] **33. Soltar las figuras vectoriales al cerrar un lienzo.** Trabajo P-M, riesgo medio. `figura_vectorial.rs:140`

## E. Sincronización y espacio en disco

- [ ] **34. ✔ Primera sincronización de chats largos.** Cada tanda de 200 mensajes relee el chat entero, y al recibir lo reescribe. Los primeros arreglos son P y riesgo bajo; juntar tandas es G y riesgo medio. `crates/pindesk-sincro/src/protocolo.rs:1620`, `crates/pindesk-proyecto/src/vista.rs:1993`
- [x] (0.25.36) **35. ✔ Al recibir un mensaje, no analizar todo el chat** solo para saber cuál es el último. Trabajo P, riesgo muy bajo. `vista.rs:2054`
- [ ] **36. ✔ Cada sincronización recorre todas las carpetas dos veces.** Trabajo P la primera parte, M unirlas; riesgo bajo. `crates/pindesk-sincro/src/disco.rs:402`, `diario.rs:1294`
- [ ] **37. ✔ La base de datos rápida crece sin límite.** Su tabla `diario` nunca se limpia; además reimporta el chat entero por cada mensaje. Limpiar es P; importar solo lo nuevo, M y riesgo medio. `crates/pindesk-almacen/src/sqlite/mod.rs:886`, `migracion.rs:739`
- [ ] **38. ✔ Las papeleras de capturas y proyectos no se vacían nunca**, y la de mensajes solo si sincronizas. Arreglo: limpieza diaria y, en Ajustes, cuánto ocupa cada cosa, con «Vaciar». Trabajo P-M, riesgo medio porque borra. `galeria_capturas.rs:341`, `almacen.rs:1405`, `borrados.rs:1838`
- [ ] **39. Copias de los chats**: comprimirlas y no releerlas todas al limpiar. Trabajo P-M, riesgo medio (formato común con el móvil). `crates/pindesk-sincro/src/copias.rs:489`
- [ ] **40. Menos lecturas repetidas al inventariar** chats con muchos adjuntos, marcas de borrado y filas enlazadas. Trabajo P-M, riesgo bajo-medio. `vista.rs:125`, `:1966`, `:2397`, `disco.rs:472`, `copias.rs:172`
- [ ] **41. Guardar un lienzo no debe pagar la limpieza del día**, y repasar los pendientes al acabar la vuelta en vez de cada 0,4 s. Trabajo P, riesgo bajo-medio. `lienzo_al_guardar/pendientes.rs:460`, `crates/pindesk-sincro/src/protocolo.rs:122`

## F. Funciones que se echan en falta

- [x] (0.25.37) **42. ✔ Buscar texto con Ctrl+F en planos, hojas de cálculo y modelos 3D.** En el plano y el 3D, hoy Ctrl+F encuadra; en la hoja no hace nada. El buscador del plano ya existe, pero solo lo usa el asistente. Trabajo M, riesgo bajo. `crates/pindesk-cad/src/ventana.rs:3920`, `ventana3d.rs:2588`, `plano_cad/textos.rs:122`, `visor_hoja/logica.rs:177` **En las presentaciones de un plano no se busca**: los textos se saben en el «Modelo», y lo dice.
- [x] (0.25.37) **43. «Buscar en PinDesk» también por el texto de dentro de las capturas.** La galería ya lo tiene leído. Trabajo M, riesgo bajo. `buscar_todo.rs:226`, `galeria_capturas.rs:417` **Solo dentro de PinDesk**: el plugin de Flow Launcher sigue buscando por el nombre.
- [x] (0.25.37) **44. Hoja de teclas con «?» en cada visor.** La misma tecla hace cosas distintas según el visor, y Ctrl+2 (marcador 2) no responde porque lo coge un atajo general. Trabajo M, riesgo bajo. `visor.rs:2718`, `lector_pdf.rs:4130`, `crates/pindesk-store/src/comandos.rs:276` **Ctrl+2 sigue escondiendo los pines** (lo pidió el dueño): para el marcador 2, Alt+2; vale con todos los números.
- [ ] **45. Primeros pasos que enseñen lo mejor**: capturar, pinear, medir en un plano, grabar una clase y emparejar el móvil. Hoy son 3 tareas y ninguna habla de eso. Trabajo M, riesgo bajo; acordarlo con Android. `crates/pindesk-proyecto/src/ejemplos.rs:94`
- [ ] **46. Mensajes que salen en español en los otros 13 idiomas.** Importa para la Microsoft Store. Trabajo M, riesgo bajo. `herramientas/textos-fijos-pendientes.txt`
- [ ] **47. Narrador en pines, planos, 3D e instalador.** El pin ya lleva título (0.25.35); falta el resto. Trabajo G; riesgo bajo. `crates/pindesk-pin/src/ventana.rs:838`, [accesibilidad-windows.md](accesibilidad-windows.md)
- [ ] **48. Encender la edición de croquis 3D.** Está hecha y apagada: un móvil con el croquis abierto puede pisar lo del PC. **Esperar al arreglo de Android.** Riesgo alto si se enciende antes. `croquis3d.rs:45`, [croquis3d-windows.md](croquis3d-windows.md)
- [ ] **49. El navegador recuerda las páginas de la última vez.** Trabajo P-M, riesgo bajo. `apps/pindesk/src/navegar/ventana.rs`

## Orden que propongo

1. **Tanda 1, no perder nada y avisar:** 1 a 10, más el título del pin (47).
2. **Tanda 2, fluidez y batería con poco trabajo:** 11, 12 (icono), 13, 18, 21, 22, 24, 26, 27, 29 y 35.
3. **Tanda 3, lo que más se echa en falta:** 42, 43 y 44.
4. **Tanda 4, chats grandes, sincronización y disco:** 14, 15, 16, 17, 19, 20, 34, 36, 37 y 38.
5. **Con medidas en un Windows real antes:** 28, 30, 31 y 32.

## Lo que no se miró a fondo

El editor del lienzo y su motor de dibujo, el lector de Word, las cachés del visor 3D y CAD, los motores de voz, las
fórmulas de las bases, y la calidad del OCR.
