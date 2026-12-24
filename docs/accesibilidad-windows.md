# PinDesk para Windows con un lector de pantalla

Que el Narrador de Windows, NVDA y JAWS puedan leer y manejar PinDesk, que se
dibuja entero a mano (Direct2D) y no tiene ni un control de Windows. En Android
lo hace Compose con `contentDescription` y `semantics`; aqui hay que ponerlo.

## Como se dibuja y se reparten los clics (inventario, 24-dic-2026)

- **Todas las ventanas de `apps/pindesk` son `VentanaOverlay`**
  (`pindesk-shell/src/overlay.rs`): una clase (`PinDeskOverlay`), un WndProc que
  solo encola `EventoOverlay` y un bucle por ventana que los reparte.
- **Todas pintan igual**: `Superficie::empezar`, `MotorRender::dibujar(|p| …)` y
  `presentar`. Todo el texto pasa por cinco metodos del `Pintor`.
- **Los clics** se reparten de tres maneras:
  - lo pulsable **se apunta al pintar** y el raton mira esa lista: el chat
    (`Abierto::zonas`), `ventanita::Botones`, `sincronizar::Lienzo`, la hoja
    Pro, Figuras;
  - **una disposicion pura** que usan el pintado y el raton: los ajustes
    (`pindesk_ui::ajustes::partes_de_fila`), los menus (`menu_v2::colocar`),
    el cuadro de enviar, la contrasena, la lista de chats;
  - el lienzo y los visores, por donde caen las cosas del documento, con sus
    barras aparte.
- **Fuera de eso** (ventanas con su propia clase): los pines
  (`pindesk-pin`), el plano 3D (`pindesk-cad`), el instalador y los avisos de
  la bandeja.
- **Ya se leian**: el editor de notas (RichEdit de Windows), los visores de web
  (WebView2 trae lo suyo) y los dialogos de Windows.

## Lo que hay

```
  pintar un fotograma            hilo de la ventana            hilos de UI Automation
  ───────────────────            ──────────────────            ──────────────────────
  Pintor::texto, recortes,       Arbol (papel, nombre,         Nodo (Arc de la ventana
  rellenos opacos, y    ──────►  valor, estado, caja,  ──────► + clave): mira el ultimo
  Pintor::accesible(zona)        donde se pulsa)               arbol, que no cambia
                                        ▲                              │
                                        └── un clic de verdad ◄────────┘ pulsar, enfocar…
```

- **`crates/pindesk-accesible`** (portable, sin `unsafe`): `apunte` recoge lo que
  se pinta, `arbol` monta el arbol, `novedades` dice que cambio, `texto` anda por
  lo escrito en una caja y `ventana` guarda el ultimo arbol de cada una.
- **`pindesk-render/src/accesible.rs`**: el `Pintor` apunta los textos, los
  recortes y lo que tapa un relleno opaco; y pinta el anillo del foco.
- **`pindesk-shell/src/narrador.rs`**: UI Automation (`WM_GETOBJECT`), los avisos,
  Tab y las teclas del foco.

**No hay una lista paralela.** El arbol de un fotograma son las cosas que ese
fotograma pinto: si un panel tapa otro, lo tapado sale del arbol; si algo se
recorta, su caja tambien. El nombre de un boton sin nombre propio es el texto que
lleva pintado encima. Pulsar un elemento encola los mismos eventos que el raton
en su sitio, asi que hace exactamente lo mismo que un clic.

**Sin lector no cuesta**: nada se apunta hasta que alguien pregunta por la ventana
(por texto pintado se lee un `Cell`), y `uiautomationcore.dll` se carga entonces.
Tras un minuto sin preguntas, y sin nadie escuchando, se deja de apuntar.

### Por que UI Automation con el crate `windows` y no `accesskit`

Se miro `accesskit` 0.24 con `accesskit_windows` 0.34 (MIT o Apache-2.0: pasa
`deny.toml`; usa el mismo `windows` 0.62). Encaja con ventanas propias y trae el
texto hecho, pero:

- **Entra en panico en llamadas que controla el otro proceso**: `SetValue` con
  UTF-16 mal formado, preguntar la caja de una ventana que se acaba de cerrar
  (`ClientToScreen(...).unwrap()`), un `UiaRaiseAutomationEvent` que falle. El
  ejecutable va con `panic = "abort"`: cualquiera de ellos cerraria PinDesk, y
  `catch_unwind` no sirve. Habria que mantener una copia modificada.
- Avisa en el hilo de la ventana, que se quedaria esperando a un lector lento.
- Hay que traducirle el arbol igual: lo que de verdad cuesta (sacarlo de lo que se
  pinta) es lo mismo con el o sin el.
- Son cinco crates mas para lo que aqui son unas mil lineas con `// SAFETY:`.

A cambio nos toca a nosotros lo que falte (ver abajo).

### Reglas de hilos y vida

- Un objeto COM guarda el `Arc` de la ventana y una clave, nada mas. El candado del
  arbol solo se tiene para copiar un puntero.
- Al cerrarse la ventana (`WM_DESTROY`) queda marcada: lo que el lector aun tenga
  contesta `UIA_E_ELEMENTNOTAVAILABLE`.
- Con un cuadro de Windows delante (ventana apagada) los pedidos se descartan.
- Lo que pide el lector se apunta (tope de 32) y se despierta a la ventana con
  `PostMessage`; la llamada vuelve en el acto.
- Los avisos salen de un hilo aparte con cola de 64: si un lector se cuelga, se
  pierden avisos y la ventana sigue.
- «No hay» se contesta con un puntero nulo escrito de verdad. El crate `windows` no
  deja (devuelve bien y no toca la salida); por eso las tres interfaces base se
  declaran en `narrador::crudas`. La prueba con wine se caia por esto.

### Privacidad

- Un campo de clave es `Papel::Clave`: se anuncia protegido y **nunca** lleva valor,
  ni lo que se pinte dentro (tampoco con el ojo abierto).
- Los codigos para emparejar, invitar o entrar se pintan dentro de
  `apunte::secreto` o `CajaLinea::como_clave`: en el arbol solo esta «Codigo en
  pantalla: no se lee en voz alta».
- **Una ventana nueva que ensene un codigo o una clave tiene que hacer lo mismo.**
  `crates/pindesk-accesible/tests/secretos.rs` mira el codigo de la app y falla si
  uno de los sitios conocidos se pinta sin callarlo; lo nuevo se anade a su tabla.
- Lo que aun asi parezca una clave (un enlace con `?token=`, `usuario:clave@`, una
  `sk-…`, `pindesk://emparejar`, el texto de un QR de PinDesk) sale tapado
  (`claves::sin_claves`). De lo escrito en una caja se tapa solo ese trozo, con el
  mismo largo, y lo demas se sigue leyendo.
- El lector solo puede escribir en una caja encendida y a la vista, y no se teclea
  hasta que un fotograma dice que el foco esta en ella. En una de clave, solo si ya
  tenia el foco.

## Como se pone en una ventana

Los textos salen solos. Para lo pulsable, al lado de donde se pinta y DESPUES de su
fondo:

```rust
p.accesible(|| Zona::nueva(Papel::Boton, caja).nombre(textos.t("…")).foco(enfocado));
p.grupo_accesible(|| Zona::nueva(Papel::Lista, zona).nombre("…"), || pintar_filas(p));
pindesk_accesible::apunte::modal();   // antes de un cuadro o un menu
```

- `clave(…)` con lo que distingue al elemento (el id de un mensaje) si su nombre
  cambia: sin ella el lector pierde donde estaba.
- Lo de una lista que no se ve, con `.fuera(true)`, y el bucle atiende
  `EventoOverlay::LlevarALaVista(clave)`.
- Tab, si la ventana no lo usa: `narrador::tabular(hwnd, shift)`. Intro y espacio
  pulsan, las flechas recorren una lista, Esc quita el anillo.
- Algo que decir sin pintarlo: `pindesk_accesible::ventana::anunciar`.
- `Arbol::escrito()` da el arbol en texto, para las pruebas.

## Contraste alto de Windows

Con un tema de contraste puesto (Ajustes, Accesibilidad), PinDesk se pinta con los
colores del sistema (`GetSysColor`): `aurora::fijar_contraste` hace con ellos la
paleta de la que salen todas. Se mira al nacer cada ventana y cuando Windows avisa
de que cambio; al quitarlo vuelve el tema de antes. El lienzo, los documentos y las
fotos siguen con sus colores.

## Plan por tandas y como esta

| Tanda | Que | Estado |
|---|---|---|
| 1 | La pieza comun, el chat, la lista de chats, los menus, los cuadros y Ajustes | Hecha |
| 1 | Region viva: mensajes que llegan y avisos | Hecha |
| 2 | Contraste alto | Hecha |
| 3 | Mesa: la tabla por celdas (fila, columna, cabeceras) y los botones de las demas vistas | Hecha; sin seleccionar varias celdas con el lector |
| 3 | Tareas: tablero, subtareas, buscador, Programadas y Horario | Hecha |
| 3 | La barra comun de los visores (PDF, Word, HTML, notas, Office, hojas), su riel y la pastilla de pantalla completa | Hecha |
| 3 | El lienzo: que es un dibujo, y su caja de herramientas | Hecha |
| 4 | Las barras de los visores que faltaban: leer en voz alta, que suba sola, los espacios de los lados y los marcadores | Hecha |
| 4 | La galeria de capturas (celdas, casillas, barra) y su visor | Hecha |
| 4 | La captura: los modos, las acciones, confirmar, «Al chat» y la chapa de la clase | Hecha; la zona se elige con el raton |
| 4 | Las celdas del visor de hojas de calculo, con su fila y su columna, y las pestanas | Hecha; de lejos, solo las que tienen algo |
| 5 | El panel lateral del lienzo (colores, grosores) | Solo se leen sus textos |
| 5 | El texto de un PDF pintado como imagen | Sin hacer; «Solo texto» si se lee |
| 5 | Ventanas con su propia clase: los pines y su barra, el plano CAD y el modelo 3D, el instalador | Sin hacer: salen como una ventana con su titulo |

Las demas ventanas que son `VentanaOverlay` se leen por sus textos y salen con su
titulo; sus botones hay que decirlos como arriba. Las que usan `ventanita::Botones`
lo tienen casi hecho: `Botones::decir` al acabar de pintar, como en Tareas.

**La barra de un visor es otra ventana** (va encima de la suya). Con un lector de
pantalla (`entorno::lector_de_pantalla`: el aviso de Windows que encienden NVDA y
JAWS, o el Narrador en marcha; no un teclado tactil ni un gestor de claves) leyendo el visor y el teclado en el se queda a la vista, pero Tab no entra en ella:
se llega con el modo de examen o con sus teclas.

## Probarlo

- `cargo test -p pindesk-accesible`: el arbol, sin ventanas.
- Con wine: la prueba `narrador` de `pindesk-shell` recorre una ventana con un
  cliente de UI Automation de verdad, y las de la app (`la_tabla_se_lee`,
  `las_tareas_se_leen`, `cada_seccion_se_lee`, `el_chat_pintado_se_lee`,
  `la_barra_dice`) pintan cada ventana y miran su arbol. El de wine no trae
  recorrido por el arbol ni patrones: esos se llaman en el proveedor.
- **A mano, en Windows**: Win+Ctrl+Intro enciende (y apaga) el Narrador.
  1. Abre PinDesk: tiene que decir la ventana y la caja de escribir.
  2. Tab y Mayus+Tab: el anillo blanco y negro y la voz van a la vez.
  3. BloqMayus+flechas recorre los mensajes; Intro o espacio pulsa.
  4. Clic derecho en un mensaje: solo se lee el menu.
  5. Que llegue un mensaje de otro aparato: se dice quien y que, una vez.
  6. Ajustes, una clave: dice que es protegida y no la lee.
  7. Con Accessibility Insights o Inspect.exe se ve el arbol entero.
  8. Con NVDA, lo mismo: Insert+flecha abajo lee seguido.
