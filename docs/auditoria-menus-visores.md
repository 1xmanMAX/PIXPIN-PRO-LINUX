# Auditoría de menús de los visores (12-dic-2026)

Petición del dueño: «que todo tenga lógica y sentido: no funciones duplicadas, triplicadas, funciones
de más; que en los tres puntitos de cualquier visualizador no me aparezcan funciones duplicadas».

## Criterio

Sigue el de los commits 4cfbc29a, 666db1e8 y 716218c5, más las reglas del dueño de esta tarea.

- **Barra de arriba, siempre:** día/noche, «Abrir con» (↗), pantalla completa, fijar encima y
  compartir. Van con el mismo icono y hacen lo mismo en todos los visores.
- **El «⋮» no repite** nada que ya tenga botón en la barra o en el riel, ni los atajos universales
  (Ctrl+C, Ctrl+P, Ctrl+S, Ctrl+Z, Esc, F11).
  - Si una entrada solo tiene un atajo propio del visor (L, N, T, F, Supr…) y ningún botón, se
    queda en el «⋮» con su tecla al lado: un atajo no es un camino visible.
  - Si el «⋮» se queda con una entrada o ninguna, se quita y esa entrada va a la barra.
- **El clic derecho es el menú contextual**: se queda completo. Solo el «⋮» filtra lo que ya está
  a la vista.
- **Imprimir es Ctrl+P.** No hay «Imprimir…» en ningún «⋮».
  - **Documentos (PDF, Word/EPUB, HTML, Markdown, Office, hojas):** con marcos, Ctrl+P pregunta
    «Imprimir los marcos» o «Imprimir entero». Sin marcos, imprime entero directamente.
  - **Plano CAD:** solo se imprimen marcos. Sin marcos, Ctrl+P muestra un aviso breve («crea primero
    un marco (I)») y nunca imprime el plano entero.
  - **Modelo 3D:** con marcos imprime los marcos. Sin marcos imprime la vista, que en un modelo sí
    tiene sentido. El clic derecho en el botón del marco ofrece las dos cosas.
- **«Leer»** (en voz alta o solo texto) solo existe en los formatos de texto: PDF, Word, EPUB y lo
  que se lee como texto. No aparece en CAD, modelos, imágenes ni hojas.

## Por visor

| Visor | Quitado o movido | Por qué |
|---|---|---|
| **Pines** (imagen, vídeo, nota, PDF; `pindesk-pin`) | El «⋮» de la barra ya no repite lo que está en la barra: control propio (páginas, reproducir, sonido, abrir), Copiar, Anotar, Exportar y Cerrar. El submenú «Más» se aplana. Se quita «Imprimir los marcos» de los dos menús. «Copiar texto» ya no muestra «T», porque T alterna el modo texto. **Nuevo botón Compartir** en la barra, después de Copiar (no en pines vivos). | Cada una de esas entradas ya tenía su botón o su atajo universal. Imprimir es Ctrl+P. Compartir es un botón esencial. |
| **Word/EPUB** (`visor.rs`) | Se quita el «⋮» de la barra y de la pastilla de pantalla completa. Lo que tenía: <ul><li>Guardar página y Guardar PDF: fuera, eso es Compartir.</li><li>Abrir carpeta: fuera, eso es «Abrir con».</li><li>Ajustes de voz: van al clic derecho del botón Escuchar.</li><li>Imprimir marcos: fuera, Ctrl+P o clic derecho en el botón del marco.</li><li>Borrar marcos: fuera, cada marco tiene su papelera.</li><li>Quitar marcadores: es la fila «Quitar lo anotado» del panel de la letra.</li></ul>«Ver el PDF original» pasa a ser un botón (📄), solo si el texto viene de un PDF. G abre el panel de la letra. Ctrl+P: con marcos pregunta marcos o entero; sin marcos imprime entero. | Todo eso estaba duplicado o tenía un sitio más directo. Se arregla también un fallo: un clic en el fondo vacío del panel de la letra abría el menú. |
| **PDF** (`lector_pdf.rs`) | Ctrl+P con marcos pregunta marcos o entero. Antes imprimía solo los marcos. | Regla de Ctrl+P. El «⋮» ya se había quitado en 4cfbc29a. |
| **HTML** (`visor_html.rs`) | Se quita el botón «Navegador» porque repetía ↗. El clic en el nombre ya no abre «Abrir con» (ya está ↗). El lápiz «Editar» desaparece en los .html reales: el visor no edita. Ctrl+P: con marcos pregunta, sin marcos imprime entero. | Había dos y tres caminos para lo mismo. No hay «Editar en…» donde no se edita. |
| **Páginas de obra** (XER/Primavera, MS Project, BC3; `visor_obra`, que pasa por `visor_html`) | Lo mismo que HTML para Ctrl+P y el nombre. Mantienen el lápiz, que abre el original para editarlo. | El original sí se edita con su programa. |
| **Riel de documentos** (`visor_html/riel.rs`, compartido por HTML, MD, Office y obra) | Nuevo `imprimir_con_ctrl_p`: una sola regla de Ctrl+P para todos ellos. | Antes cada uno lo hacía a su manera. |
| **Markdown** (`notas_md/lector_web.rs` y `herramientas/lector-md`) | La barra lleva ↗ con el fichero y no lleva lápiz. En el pin, el «⋮» se queda con letra, títulos y tamaño. Ya no lleva Cambiar título, Guardar (Ctrl+S), Copia .md (Ctrl+Mayús+S) ni Word, que siguen en la ventana de notas. El clic derecho al editar pierde «Guardar» y «Guardar una copia .md»; los atajos siguen. | Atajos universales y cosas que no son del visor. |
| **Office** (`pin_office.rs`) | **Nuevo botón Compartir.** El clic en el nombre ya no abre «Abrir con» (ya está ↗). | Compartir es esencial. Había dos caminos a «Abrir con». |
| **Hojas** (CSV/xlsx; `visor_hoja.rs`) | Ctrl+P: con marcos pregunta marcos o la hoja entera; sin marcos imprime la hoja entera. | Regla de Ctrl+P. La barra ya se había limpiado en 666db1e8. |
| **Plano CAD 2D** (`pindesk-cad/ventana.rs`, `plano_cad.rs`) | <ul><li>Fuera el botón «Preguntar al asistente» y toda su función: era su único sitio.</li><li>Fuera el botón «Letras del plano» de la barra.</li><li>Imprimir y Borrar marcos salen de los dos menús.</li><li>Clic derecho en el botón del marco: imprime los marcos, sin menú.</li><li>Ctrl+P sin marcos: aviso abajo durante 5 s, sin imprimir.</li><li>El «⋮» ya no repite tema, acotar, 3D, marcador, anotar, marcos, exportar, satélite, fijar ni cerrar.</li></ul> | Reglas del dueño 3 y 4. |
| **Modelo 3D** (Revit/IFC/EDB/estructuras/LandXML; `ventana3d.rs`) | Imprimir y Borrar marcos salen de los menús. El «⋮» ya no repite planta, tema, corte, paseo, medir, aristas, marcador, fijar ni cerrar. Se quedan Quitar corte, Aislar, Vistas, Ajustes del paseo y Del modelo. | Ya están en la barra o en el riel. |
| **Puntos / replanteo** (`replanteo.rs`) | Del «⋮» salen Deshacer (Ctrl+Z), Exportar y «Ver como tabla». Exportar pasa a un botón de compartir en la barra; «Ver como tabla» era lo mismo que ↗. La barra lleva ↗ con el fichero y no lleva lápiz. | Duplicados y atajo universal. |
| **Galería de capturas** (visor) | El «⋯» de la barra del visor no repite Pinear ni Copiar, que están en esa barra. El clic derecho sigue completo. | Duplicado. |
| **Buscar todo** | El «⋯» de una fila no repite lo que hacen sus botones (el azul, «Ver en el chat», «Copiar»). Si no queda nada, la fila no lleva «⋯». | Duplicado (por ejemplo, «Copiar imagen» de una captura). |
| **Asistente** (`asistente/planos.rs`) | Fuera la «zona elegida en el visor»: ya no hay botón para elegirla. Si se pide `donde=zona_elegida` o `lo_que_se_ve`, el asistente recibe una explicación y da él la zona. | Código muerto tras quitar «Preguntar al asistente». |

## De Android 0.294 (1-ene-2027)

- Su «···» vuelve a llevar pantalla completa, día/noche, imprimir y las funciones rápidas. **En el PC
  no**: ya tienen botón en la barra o el riel, y el «⋮» no repite (regla del dueño).
- Cambiar el nombre y «Solo el texto» ya estaban en el lector (clic en el nombre y el libro abierto).
- «Aligerar el PDF» es nuevo en el lector: clic derecho sobre la hoja, sin texto elegido.
- El espacio a los lados es un botón por lado, azul mientras está puesto; sin el «−» ni el «+».

## Lo que se queda aunque parezca repetido

- **Clic derecho de pines, plano, modelo y galería.** Es el menú contextual y se queda completo,
  aunque repita botones. Solo el «⋮» filtra.
- **«Letras del plano» (L) en el «⋮» del plano.** Es el único sitio para ver las letras que faltan y
  añadir las tuyas. El aviso de letras que faltan ahora dice «pulsa L».
- **«Borrar los marcos» en el «⋮» del pin de foto.** Es la única manera visible de borrarlos todos
  de golpe.
- **Las entradas con atajo propio del visor en el «⋮»** (por ejemplo N invertir, L letras, Supr
  borrar, Ctrl+S conservar en la galería). Sin ellas, la función no tendría ningún camino visible.
- **Office: «Editar en Word» y sin día/noche.** Ese visor sí abre para editar, y la vista previa la
  pinta Office: día/noche no haría nada.
- **Galería: «Compartir» (a la Salida) y «Exportar» (la ventana común).** Son dos destinos distintos.
  Si se unen, decide el dueño.
- **Tareas: «Marcar» en el menú de la tarjeta**, aunque la tarjeta tiene su círculo. Es el menú del
  móvil (paridad con Android) y también el del clic derecho.
- **Carpetas del chat, cabecera del chat y menú del mensaje.** Son menús contextuales al estilo del
  móvil. No hay entradas repetidas con botones del mismo sitio.
- **Reproductor (la barra de lo que suena).** Su «⋮» lleva salida de audio, ir al mensaje y la letra:
  nada de eso está en la barra.

## Pendiente de decisión del dueño

- **Pines de imagen y vídeo sin día/noche, pantalla completa ni fijar.** Un pin ya está fijado
  encima, «Invertir colores» (N) hace de día/noche, y la pantalla completa no encaja en un pin
  flotante. Compartir sí se ha añadido.
- **Navegador web:** tiene su luna por sitio (con memoria) además de la luna o sol común. Se deja tal
  cual porque es una función del navegador.
- **Pin de foto con Ctrl+P:** con marcos imprime los marcos; sin marcos, elige una zona. No pregunta
  «entero» porque en una foto la zona ya cubre ese caso.
- **Herramienta del asistente `al_plano`** (`pindesk-artefactos`, compartida con Android): sigue
  ofreciendo `donde=zona_elegida` y `lo_que_se_ve`, que ahora contestan con una explicación. Hay que
  quitarlas también en Android.
