# Arrastrar en el lienzo: el imán, los avisos del ratón y el camino rápido

Fecha: 2026-11-11 · Rama `lienzo-fluido` (sobre la 0.19.0)

La queja: «con una docena de cuadros y un poco de texto, lo que arrastro va
por detrás del ratón». No era lentitud: el coste por aviso del ratón es de
microsegundos. Era el **imán**. Este documento dice qué se encontró, qué se
decidió y qué queda como estaba.

## 1. El imán es de poner puntos, no de llevar cosas

### Lo que pasaba

`Gesto::evento` pasaba **todos** los `Mover` por `enganchar`, y al mover lo
elegido la faena era `Faena::Moviendo`, con el radio multiplicado por 1,5
(21 px de pantalla). Lo que se pegaba a las anclas de las demás figuras era
el **punto de agarre** —uno cualquiera de dentro de la figura—, así que la
figura se quedaba clavada mientras el cursor recorría el radio y luego
saltaba. Y sin pista: el camino rápido de mover solo traslada una capa de
composición, no pinta nada encima.

Estirar por un tirador tenía el mismo fallo por otra puerta: lo elegido no
se excluía del imán, el tirador está pegado a su propia esquina, y la figura
crecía a saltos de un radio (medido: 13 px de golpe con el imán de fábrica).

### La regla

El imán tira del cursor **solo cuando el cursor es el punto que se pone**.
La tabla vive junto al código (`Gesto::faena`, en
`crates/pindesk-motor2d/src/gesto.rs`) y hay una prueba que la recorre
herramienta a herramienta (`la_tabla_del_iman_...`).

| Lo que pasa | Imán | Por qué |
|---|---|---|
| Trazar línea, flecha (recta, de codos, libre), rectángulo, elipse, rombo, arco, cota, escala gráfica, marco, mosaico, punto con letra | **sí** | el cursor es el punto: salida y llegada |
| Calibrar (la raya de «Escalar») | **sí** | el error de picar a pulso entra en la escala |
| Figura salida del gesto de pararse (compás, «L», forma rápida) | **sí** | desde ahí ya es una figura |
| Estirar por un tirador | **sí**, sin contar lo elegido | el tirador es un punto que se recoloca |
| **Mover lo elegido** (una o varias) | **no** | sigue al cursor 1:1 |
| Girar por el tirador de giro | no | un ángulo no es un punto: el giro iba a saltos (Mayús ya lo lleva a pasos) |
| Punta o punto de una flecha ya trazada | no (como antes) | la ayuda es el resaltado de la figura a la que se ata |
| Llevar un clavo de soldar | no (como antes) | se pegaría a lo que atraviesa |
| Lápiz, grafito, resaltador | no (como antes) | un trazo que salta se rompe |
| Texto, número de serie, emoji | no | se plantan donde se hace clic |
| Marquesina, lazo, bolita, zona | no | elegir no es dibujar |
| Goma, bote, recortar, extender, cuentagotas, soldar, marca de ángulo, foco, lupa, láser | no | trabajan sobre lo que ya hay, con su propia puntería |
| Mover la vista | no | no pasa por el gesto |

Cambios respecto a la 0.19.0: mover y girar dejan de imantar; estirar deja de
pegarse a sí mismo; texto y número de serie ya no saltan a un ancla al
plantarse; y las herramientas que no ponen puntos ya no enseñan una pista
que luego el clic no obedecía. `Faena::Moviendo` **se ha quitado** del
enumerado: nadie puede volver a cablearla por descuido.

Una herramienta nueva: si su clic pone un punto de una figura, se añade a
`Herramienta::pone_puntos` y hereda el imán. Si no, no hay que tocar nada.

### La pista siempre se ve

Un enganche sin marca parece un fallo. Tres sitios:

- **Mientras nace una figura**, la zona que se repinta es la caja de la
  figura; la marca cae en el ancla, a un radio del cursor como mucho, y a
  mucho aumento asomaba de esa caja. `Gesto::con_la_pista` mete en la
  `Region` la marca de ahora y la de antes.
- **Al estirar**, la marca entra en el trozo de lo elegido
  (`zona_de_seleccion`).
- **Al pasear el cursor en reposo y al calibrar** el gesto no pide repintar
  nada (`Gesto::pista_suelta`). El lienzo la pinta en la capa de la tinta
  (`pintar_pista_en_capa`, como la marquesina): solo el cuadrito que cambia,
  sin tocar la escena. Antes, sencillamente, no salía.

## 2. Los avisos del ratón se funden (menos al dibujar)

El editor pide «entrada fina» para la tinta: cada `WM_MOUSEMOVE` llega
precedido de los puntos que Windows fusionó (`GetMouseMovePointsEx`, hasta
64 `Muestra`) y de las muestras del lápiz. Un trazo los necesita todos.
Arrastrar una figura no, y los atendía igual: por cada uno, mover la escena,
mover la capa y **publicar la composición** (`Commit`), para acabar donde ya
decía el último.

- **En la cáscara** (`pindesk-shell`): `VentanaOverlay::pausar_historial_raton`.
  Mientras dura, el `WM_MOUSEMOVE` no pregunta por los fusionados
  (`HistorialRaton::pausar`). Soltar el botón lo quita siempre, pida lo que
  pida el anfitrión. De fábrica no hay pausa: el lector, los pines y el
  anotador, que comparten `dibujo/mano.rs`, siguen exactamente igual.
- **En el bucle del lienzo**: `Gesto::funde_avisos` dice cuándo solo cuenta
  la última posición (mover, estirar, girar, punta de flecha, marquesina) y
  `ultimos_de_racha` qué movimientos tienen otro detrás. De cada racha se
  atiende el último: un gesto y un `Commit` por vuelta. Un clic, una tecla o
  soltar parten la racha y conservan su orden.
- En reposo y dibujando no se funde nada: el siguiente pulsar puede empezar
  un trazo (y su primer movimiento recupera la historia desde el pulsar), y
  el gesto de pararse cuenta el tiempo entre puntos.

## 3. El camino rápido de arrastrar, con menos excepciones

Mover lo elegido tiene un camino rápido —se pinta una vez en la capa de la
tinta y cada aviso es una matriz y un `Commit` (`atender_en_capa`)— y uno
lento: capa congelada horneada, volcada y lo elegido repintado encima en
cada aviso. Cuatro cosas mandaban al lento, o metían un fotograma entero
justo al coger la figura:

| Caso | Antes | Ahora |
|---|---|---|
| **(a) Coger**: el clic cambia lo elegido y con ello el panel de propiedades | escena entera (20–70 ms en la HD 4000) en vez del trozo | con capas, se rehace **la capa de la interfaz sola** (`pintar_barra_y_panel`) y de la escena el trozo; el marco de lo que estaba elegido antes entra en el trozo (`zona_del_marco`) |
| (a) `zona_de_seleccion` → `None` | imagen, grafito o texto suelto **girados**: escena entera al coger y al soltar | se acotan con el cuadrado de su giro (`caja_al_girar`). Siguen sin acotarse: un velo (foco), la etiqueta de una flecha o de una cota y un texto partido girado |
| **(b) Flechas atadas** que siguen a lo movido | capa congelada volcada **entera** y ventana entera presentada en cada aviso | sigue el camino de la capa congelada, pero **solo el trozo que cambia**: lo elegido y las flechas enteras, el de antes y el de ahora (`congelar::zona_de_lo_que_cambia`). Lo mismo al estirar o girar con flechas atadas |
| **(c) Lo elegido asoma de la ventana** (o es más grande que ella) | camino lento todo el arrastre | camino rápido; si al llevarlo hacia dentro entra un trozo que no estaba pintado, la capa se **repinta donde está** y su matriz vuelve a cero en la misma composición (`asoma_mas`, `Superficie::desplazar_tinta_sin_publicar`) |
| **(d) Cámara recién movida** (la escena aún estirada por composición) | hornear la capa congelada (20–194 ms) y camino lento hasta que saliera un fotograma | se pide ya el fotograma nítido, no se hornea nada y el aviso siguiente entra en la capa de la tinta; lo elegido se quita de donde quedó pintado en ese fotograma, no de donde se pulsó |

**Por qué (b) no va en la capa de la tinta.** Se pidió dejar lo elegido en
la capa y repintar solo las flechas, o meter las flechas en la capa y
repintarla. Lo segundo obliga a repintar la capa en cada aviso (las flechas
cambian de forma) y a sacar las flechas de la escena al empezar y devolverlas
al acabar —dos trozos más, con las puntas lejos—; lo primero necesita
repintar un trozo de escena *debajo* de una capa que se mueve, con dos
presentaciones desacompasadas (la del trozo, con `Present`; la de la capa,
con `Commit`), que es justo donde aparecen los fantasmas. Sin poder verlo en
pantalla se ha preferido el camino que ya estaba probado —capa congelada y
repintar encima— quitándole lo caro: ya no se vuelca ni se presenta la
ventana, solo el trozo. Queda pendiente de medir en el equipo del usuario si
compensa llevarlo a la capa.

> **Actualizado en 7.4**: ya va en la capa. Lo que se temía (repintar la
> escena *debajo* de una capa que se mueve, con dos presentaciones
> desacompasadas) no hace falta: la escena se toca solo al coger y al soltar,
> como con lo elegido solo, y en medio la capa se repinta entera con lo
> elegido y las flechas, sin correrse.

## 4. Guías de alineación al mover (apagadas de fábrica)

Lo que el imán de mover quería ser y no era. `crates/pindesk-motor2d/src/guias_alineacion.rs`,
lógica pura con sus pruebas; el gesto la llama al mover (`Gesto::con_guias`).

- **Qué casa**: las seis rectas de la caja de lo elegido —izquierda, centro
  y derecha; arriba, centro y abajo— con las mismas seis de cada vecino.
  Con varias figuras elegidas, la caja del conjunto.
- **Por ejes**: si solo casa la X, la Y sigue al cursor pixel a pixel (y al
  revés). La figura resbala a lo largo de la guía.
- **Umbral**: 6 px de pantalla (`[guias] umbral_px`). **Histéresis**: se
  entra a menos de 6 y no se suelta hasta pasar de 9 (×1,5); sujeto a una
  recta no se salta a otra hasta soltarse. Sin eso, la guía parpadea.
- **Vecinos**: los da el índice espacial de siempre (`indice::Rejilla`),
  montado una vez por arrastre y preguntado por dos franjas —a lo ancho y a
  lo alto de lo elegido, 1600 px de pantalla a cada lado—. No se recorre la
  escena. No cuentan lo elegido, lo de dentro de sus marcos ni las flechas
  que lo siguen.
- **Siempre con su línea**: magenta, de un píxel, del vecino a lo elegido.
  En el camino rápido se pinta en la capa de la tinta con lo elegido; como
  las guías no viajan con la capa, mientras hay alguna la capa se repinta en
  cada aviso (lo elegido, de su caché, y las rayas) y su matriz vuelve a
  cero en la misma composición. Sin guías a la vista no cambia nada.
- **Alt** las apaga mientras se mantiene; lo que estaba sujeto vuelve a
  donde dice el cursor. (No había otra tecla de «sin ajuste»: Ctrl y Mayús
  son «figura perfecta».)
- **Ajuste propio**: Ajustes → Lienzo → «Guías de alineación al mover»,
  junto al imán pero con su interruptor y su tabla (`[guias] activo`).
  **Apagadas de fábrica**: mover no ajusta a nada si no se pide. Vale en
  vivo, también para el lienzo que ya está abierto.
- Apagadas no cuestan nada: ni una cuenta ni una reserva por aviso
  (`tests/asignaciones.rs` sigue pasando).

## 5. Dos cosas menores que se pagaban en cada vuelta

- **`tema::fijar_hojas`** se llama en cada vuelta del bucle. De día salía al
  instante, pero reservando un mapa vacío cada vez; de noche con plantillas
  sacaba la huella de la escena entera con SipHash, y moviendo o estirando
  —la huella cambia en cada aviso— rehacía además el mapa de hojas entero.
  Ahora: el mapa vacío es uno por hilo y se presta; la huella es una
  multiplicación y un giro por palabra; y **a mitad de un arrastre no se
  fijan** (qué hojas hay y cuál es su papel no cambia mientras se arrastra):
  se vuelven a fijar en la vuelta en que acaba el gesto, antes de pintar.
- **`Elemento::caja()` de un trazo a mano** recorría todos sus puntos en
  cada llamada, y se llama por cada elemento al mirar qué hay bajo el ratón.
  Los trazos de 24 puntos o más la guardan (`CajaHecha`, en `Extras`, fuera
  del fichero y de las comparaciones) con un sello de lo que la decide:
  versión, cuántos puntos, primero, último, el de en medio y grosor. Con
  átomos, para que `Elemento` siga siendo `Sync`.

## 6. La medida

El banco con el que se encontró el fallo, ahora de puerta:
`crates/pindesk-motor2d/tests/mover_sigue_al_cursor.rs`. Ventana de
1200×700 px, N cuadros y textos al azar, una figura arrastrada por tres
recorridos de 1100 avisos de un píxel, 8 dibujos por fila en la tabla (la prueba usa 4, para no tardar). Imán de fábrica
del editor (con cruces, cantos y tangentes). En píxeles de pantalla.

| N | zoom | antes: a >3 px del cursor | antes: avisos parado | antes: salto mayor | ahora: a >3 px | ahora: parado | ahora: error mayor |
|--:|--:|--:|--:|--:|--:|--:|--:|
| 0 | 1 | 0,0 % | 0,0 % | 1,4 px | 0,0 % | 0,0 % | 0,0 px |
| 3 | 1 | 7,0 % | 5,1 % | 28,5 px | 0,0 % | 0,0 % | 0,0 px |
| 6 | 1 | 12,0 % | 8,7 % | 34,6 px | 0,0 % | 0,0 % | 0,0 px |
| 12 | 1 | 21,3 % | 15,6 % | 42,4 px | 0,0 % | 0,0 % | 0,0 px |
| 20 | 1 | 31,1 % | 23,9 % | 40,2 px | 0,0 % | 0,0 % | 0,0 px |
| 30 | 1 | 40,7 % | 32,4 % | 41,8 px | 0,0 % | 0,0 % | 0,0 px |
| 50 | 1 | 49,6 % | 43,0 % | 41,5 px | 0,0 % | 0,0 % | 0,0 px |
| 3 | 0,5 | 4,0 % | 3,9 % | 40,0 px | 0,0 % | 0,0 % | 0,0 px |
| 6 | 0,5 | 6,4 % | 6,1 % | 40,0 px | 0,0 % | 0,0 % | 0,0 px |
| 12 | 0,5 | 12,6 % | 12,0 % | 40,0 px | 0,0 % | 0,0 % | 0,0 px |
| 20 | 0,5 | 21,7 % | 20,5 % | 41,9 px | 0,0 % | 0,0 % | 0,0 px |
| 30 | 0,5 | 27,9 % | 26,5 % | 40,0 px | 0,0 % | 0,0 % | 0,0 px |
| 50 | 0,5 | 37,4 % | 36,4 % | 42,2 px | 0,0 % | 0,0 % | 0,0 px |

«Salto mayor» ahora es 1,4 px: el paso del propio cursor.

## 7. La latencia: lo arrastrado contra el cursor del hardware

Rama `lienzo-latencia` (sobre la 0.19.1). Con el camino rápido ya perfecto
—una matriz y un `Commit` por aviso—, lo arrastrado seguía un poco detrás de
la flecha. No es coste: es **por dónde llega cada uno a la pantalla**.

### 7.1 El camino, paso a paso (medido en el código, no supuesto)

Lo que pasa desde que el ratón se mueve hasta que se ve, en el camino rápido
(mover lo elegido sin flechas atadas):

| # | Paso | Dónde | Cuánto |
|--:|---|---|---|
| 1 | El ratón informa (USB: cada 8 ms a 125 Hz, cada 1 ms a 1.000 Hz) y win32k recoloca **el cursor del hardware**, que sale en el siguiente barrido | Windows | 0–1 refresco (media ½) |
| 2 | La cola del hilo despierta: `esperar_eventos_o_senal` es `MsgWaitForMultipleObjectsEx(QS_ALLINPUT, MWMO_INPUTAVAILABLE)`, con la señal de la cadena **y** la entrada; vuelve con la entrada sin esperar a la señal | `pindesk-shell/src/overlay.rs` | µs |
| 3 | `bombear_pendientes` → `WndProc` (`WM_MOUSEMOVE`, `GetWindowRect`, sin historial: `pausar_historial_raton`) → cola propia | `overlay.rs` | µs |
| 4 | La vuelta: de la racha solo el último (`ultimos_de_racha`), `Mano` → `Gesto::evento` → `atender_en_capa` → `Superficie::desplazar_tinta` (`SetTransform2` + `Commit`) | `ventana_editor.rs` | decenas de µs |
| 5 | `Commit` es asíncrono. **No** hay `WaitForCommitCompletion` ni `DwmFlush` en el camino (`DwmFlush` solo está en `esperar_composicion`, la foto al cerrar el anotador, y en el visor 3D de CAD) | `superficie.rs` | 0 |
| 6 | DWM recoge el lote **al empezar** su fotograma, en el refresco siguiente (V1), y lo enseña en el refresco de después (V2) | DWM | (V1 − t) + 1 refresco |

Aviso → pantalla: entre **1 y 2 refrescos** (17–33 ms a 60 Hz). El cursor:
entre 0 y 1. **La diferencia es un refresco justo, esté donde esté el aviso
dentro del fotograma**: 17 ms a 60 Hz, que a 1.000 px/s son 17 px. Es el
fotograma de DWM, y ninguna lectura tardía lo quita.

Lo que se miró y está bien:

- **La cadena**: `CreateSwapChainForComposition`, `FLIP_SEQUENTIAL`, dos
  mapas, `FRAME_LATENCY_WAITABLE_OBJECT` y `SetMaximumFrameLatency(1)` en las
  superficies del lienzo (`nueva_baja_latencia`, `nueva_con_capas`). Las del
  lector, el visor y los pines (`Superficie::nueva`) no llevan señal ni
  latencia 1: presentan con intervalo 0 y no esperan a nada.
- **`DXGI_PRESENT_ALLOW_TEARING` y el *independent flip* no aplican**: el
  rasgado exige que la cadena sea lo único que hay en pantalla (pantalla
  completa, sin nada encima) y aquí hay un árbol de DirectComposition con
  tres visuales (escena, tinta, interfaz) que DWM compone siempre; la HD 4000
  (Ivy Bridge) tampoco tiene planos superpuestos. Y el camino rápido ni
  siquiera presenta: es un `Commit`.
- **No se espera a la señal antes de leer el ratón**: el bucle atiende los
  avisos en cuanto llegan y la señal solo frena el *pintar* de la escena.
- **`DCompositionWaitForCompositorClock` no se usa**, y a propósito: solo
  existe en Windows 11 y despierta **al empezar** un fotograma del
  compositor, que es justo el peor momento para publicar entrada (el lote
  espera el fotograma entero). Publicar «justo antes de que DWM componga»
  tampoco ganaría nada en el camino rápido: el cursor solo se mueve con un
  informe del ratón, y cada informe ya despierta el bucle y se publica al
  instante; lo que se publicaría antes del plazo es el mismo punto.

Lo que sí metía retraso, y se ha quitado:

| Caso | Antes | Ahora |
|---|---|---|
| El hilo estaba ocupado (repintar el trozo al coger, la capa de la interfaz) | se publicaba el punto del mensaje, ya viejo | **lectura tardía**: el último movimiento de la tanda se atiende con `GetCursorPos` (`overlay::cursor_para_arrastre`: solo ratón de verdad y con el botón pulsado de verdad; si detrás viene un soltar, se usa el del mensaje). Vale para mover, estirar, girar, la punta de una flecha y la marquesina |
| B1 (`[rendimiento] ritmo`, apagado de fábrica) con un fotograma pendiente | dormía sin sacar nada de la cola, también arrastrando | **nunca con algo arrastrándose en la capa** |
| **Flechas atadas** (mover una caja con flechas) | capa congelada horneada al coger y, en cada aviso, esperar la señal → pintar el trozo → `Present1(1)` → DWM: **2–3 refrescos** por detrás del cursor | **en la capa de la tinta** (7.4): ~1 refresco |
| **Estirar y girar** | lo mismo que las flechas | **en la capa de la tinta** (7.5): ~1 refresco |
| El refresco que DWM le lleva al cursor | 1 refresco | **predicción** (7.2): en movimiento sostenido, ~0,15 refrescos; parado, 0 |

### 7.2 Predecir el ratón (encendido de fábrica)

`crates/pindesk-motor2d/src/prediccion_arrastre.rs`, puro y con sus pruebas.
Es lo de Windows Ink o el predictor de Chrome, en pequeño:

- velocidad por **mínimos cuadrados** de las últimas 6 muestras (de los
  últimos 60 ms), con la hora en que el bucle las atendió;
- **frena antes que el ratón**: se usa la menor entre la de la recta y la del
  último tramo; **en las curvas, menos** (coseno del giro al cuadrado); dando
  la vuelta, nada;
- **parado, nada**: con la última muestra de hace más de 1,5 intervalos se
  apaga en el intervalo y medio siguiente. Como parado no llega ningún aviso,
  el bucle vuelve a mirar solo (`revisar_en_ms`) y corre la capa a su sitio;
- tope de 40 px, nada por debajo de 60 px/s, y se adelanta el 85 % del
  horizonte (quedarse algo corto no se ve; pasarse, sí);
- **horizonte**: lo que falta para el siguiente fotograma de DWM más un
  periodo (`horizonte_de_arrastre`, de `IDCompositionDevice::GetFrameStatistics`),
  como mucho dos periodos.

**Solo mueve la capa de composición**: la figura, el gesto y lo que se
guarda van donde dice el cursor, y al soltar se pinta donde está de verdad.
Por eso es seguro encenderla de fábrica. Solo en el modo que se corre: con
guías de alineación a la vista, flechas atadas, estirando o girando, nada
(lo elegido no va 1:1 con el cursor, o la capa se repinta).

Ajustes → Lienzo → «Predecir el ratón al arrastrar» (`[arrastre] predecir`).
Vale en vivo.

### 7.3 El cursor dibujado (apagado de fábrica)

Ajustes → Lienzo → «Cursor dibujado al arrastrar» (`[arrastre]
cursor_dibujado`). Al coger algo con el ratón se esconde el cursor de
Windows y la cruz de mover (`pindesk_ui::cursor_dibujado`, la de
`IDC_SIZEALL`) se pinta **en la misma capa** que lo arrastrado, en el punto
donde está el ratón: la matriz los corre juntos y no pueden separarse nunca,
ni un píxel, ni un fotograma.

Por qué apagado: el cursor también va ese refresco por detrás de la mano (es
el precio de ir pegado a la figura), y con un cursor grande de
accesibilidad la cruz dibujada sale al tamaño de la escala de la pantalla,
no al del cursor elegido. Con la predicción encendida la diferencia casi no
se ve; esto es para quien quiera la garantía.

El cursor siempre vuelve: esconder es `SetCursor(NULL)` (no `ShowCursor`, sin
contador que se pueda descompensar); `VentanaOverlay::esconder_cursor(false)`
al acabar el arrastre (soltar, Escape, perder lo cogido); la cáscara lo
devuelve sola en `WM_CAPTURECHANGED` (soltar, Alt+Tab, otra ventana que coge
el ratón) y al destruir la ventana (un cierre o un fallo a mitad); y si el
proceso muere, la siguiente ventana por la que pasa el ratón pone el suyo.

### 7.4 Flechas atadas, en la capa

Mover una caja con flechas atadas ya no va por la capa congelada. Las
flechas se pintan en la capa de la tinta con lo elegido, y como cambian de
forma en cada aviso, la capa **se repinta**: el trozo de antes y el de ahora
(`zona_de_lo_arrastrado`, con las flechas), lo elegido de su caché, como
mucho una vez por composición de DWM (`espera_de_tinta`, igual que el trazo)
y con lo último que dijo el ratón. La escena no se toca:

- **al coger**, se quita de ella lo elegido y sus flechas en el trozo donde
  están pintados (`zona_pintada_al_coger`: se mide al pulsar, con las flechas
  como estaban, y se vuelve a medir tras cada fotograma de escena mientras
  dura el gesto, por si la capa entra más tarde, con la cámara recién
  movida);
- **mientras**, la escena no pinta ni lo elegido ni esas flechas
  (`va_en_la_capa`), también si algo la repinta entera: ningún fantasma;
- **al soltar**, se devuelven en su trozo, con las flechas que la capa llevaba
  (`flechas_en_capa`, porque el gesto ya las olvidó al soltar).

Si no se sabe acotar el trozo (la etiqueta de una flecha) o fuera de él algo
depende de lo que se mueve (una lupa que lo mira, un mosaico encima:
`congelar::zona_de_lo_que_cambia`), sigue el camino de antes, con su capa
congelada. Ya no queda camino lento para el caso de siempre.

### 7.5 Estirar y girar

No pueden ser una traslación, pero sí lo mismo que las flechas: el modo que
repinta. Cada aviso es repintar en la capa el trozo de lo elegido (de antes y
de ahora, con el marco, los tiradores y la pista del imán), sin capa
congelada que hornear al coger (20–194 ms) ni fotograma de escena que
presentar y esperar. Y se benefician de la lectura tardía. Fuera de la capa
(sin capas, con lupas o mosaicos) siguen como estaban: el trozo sobre la
capa congelada, que ya era una zona pequeña.

Lo que no sale en la capa: los ángulos en vivo de las esquinas que se tocan
(`construir::angulos_en_vivo`), como tampoco salían al mover por el camino
rápido. Vuelven al soltar.

### 7.6 Los otros anfitriones de `dibujo/mano.rs`

El lector (PDF, Word, libro, `lector_pdf.rs`, `visor.rs`) y la tinta de las
páginas web (`visor_html/riel.rs`) piden entrada fina y no paraban el
historial del ratón al arrastrar: cada aviso traía hasta 64 puntos y cada uno
era una pasada del gesto (y, en el lector, la huella de la capa entera,
`Capa::huella`). Ahora llaman a `pausar_historial_raton` igual que el lienzo:
un aviso, una pasada.

**El camino rápido de la capa no se les ha puesto**, y no por descuido: esas
ventanas usan `Superficie::nueva`, sin capas, porque su tinta se pinta en la
misma pasada que el documento («por qué la tinta no tiembla», en
`lector_tinta.rs`). Darles capas obliga a rehacer cómo pintan el documento,
el desplazamiento y el zoom de cada una, y no se puede probar aquí. Los pines
(`pines.rs`) no piden entrada fina y pintan con el motor del pin. La ventana
«Figuras» (`ventana_chat/figuras.rs`) no usa `Mano`: arrastra el dibujo
entero con su propio código y repinta una vista pequeña.

### 7.7 Medirlo en el equipo de verdad: `PINDESK_MEDIR_ARRASTRE`

Con la variable puesta (cualquier valor) antes de abrir PinDesk:

```bat
set PINDESK_MEDIR_ARRASTRE=1
"C:\ruta\de\PinDesk.exe"
```

cada aviso que mueve la capa deja una línea `medir arrastre` en el registro
(`<raíz de PinDesk>\registros\pindesk.log.AAAA-MM-DD`):

| Campo | Qué es | Qué se espera |
|---|---|---|
| `clase` | `traslada` (la matriz) o `repinta` (flechas, estirar, girar) | |
| `aviso_a_atendido_ms` | del `WndProc` a que el bucle lo mira | < 1 ms; más es el hilo ocupado |
| `atendido_a_publicado_ms` | gesto, capa y `Commit` (o el repintado) | < 0,5 ms traslada; unos ms repinta |
| `cursor_por_delante_px` | cuánto se había movido ya el cursor del punto publicado, justo al publicar | 0 casi siempre (lectura tardía) |
| `lectura_tardia` | si el punto salió de `GetCursorPos` y no del mensaje | |
| `prediccion_px` | cuánto se adelantó la capa | ~ velocidad × 14 ms |
| `fotograma`, `publicado_a_inicio_ms` | Windows 11: el fotograma de DWM que lo recogió y cuánto tardó en empezar | 0–17 ms |
| `aviso_a_pantalla_ms`, `fuente` | del aviso al refresco en que sale. `dwm`: medido (Windows 11, `DCompositionGetStatistics`); `estimado`: Windows 10, `GetFrameStatistics` | 17–33 ms a 60 Hz |

Cada 120 líneas, un `medir arrastre: resumen` con la mediana y el p95.
**Cómo leerlo**: el cursor sale en el barrido siguiente al aviso (0–17 ms);
lo arrastrado, en `aviso_a_pantalla_ms`. Si la mediana pasa de unos 25 ms o
el p95 de 34, se está perdiendo un fotograma de DWM (y `publicado_a_inicio_ms`
dirá si es porque se publica tarde). Si `aviso_a_atendido_ms` sube, el hilo
está ocupado en otra cosa al arrastrar. Las funciones de Windows 11 se buscan
en `dcomp.dll` al usarse (`GetProcAddress`, `pindesk_render::reloj_dwm`):
en Windows 10 no existen y el programa no las enlaza, así que arranca igual.

Lo que hay que probar, por este orden: arrastrar rápido en círculos y parar
en seco (la predicción no tiene que pasarse ni temblar al parar); arrastrar
despacio; mover una caja con dos flechas atadas (sin restos de las flechas
viejas, ni al coger ni al soltar); estirar y girar con el imán encendido (la
pista tiene que verse); coger justo después de mover la vista con la rueda;
con «Cursor dibujado» encendido, arrastrar, soltar, pulsar Escape a mitad y
Alt+Tab a mitad (el cursor de Windows tiene que volver siempre); y en el
lector, mover una flecha anotada encima de un PDF.

## Lo que no se ha podido ver

La interfaz de Windows (Direct2D y DirectComposition) no se puede ejecutar
donde se hizo esto. Del motor (`pindesk-motor2d`) y de los ajustes
(`pindesk-store`) todo está probado; del bucle de `ventana_editor.rs`, de
`pindesk-shell` y de `pindesk-render` solo se sabe que compilan sin avisos
para Windows y que sus trozos puros pasan sus pruebas (`ultimos_de_racha`,
`asoma_mas`, el trozo con la flecha atada, la huella de las hojas). De la
sección 7, lo mismo: la predicción y la cruz del cursor tienen sus pruebas
portables y pasan; el reloj de DWM y la medida tienen pruebas que solo se
compilan; el bucle, la cáscara y las superficies solo compilan. La lista de
qué probar está al final de 7.7. Hay que
mirar en un equipo de verdad, por este orden: coger y arrastrar una figura
entre otras; coger una que asoma del borde y llevarla hacia dentro; mover
una caja con flechas atadas; coger nada más soltar la rueda; pasear el
cursor con el rectángulo puesto junto a una esquina (la pista); y las guías
encendidas.
