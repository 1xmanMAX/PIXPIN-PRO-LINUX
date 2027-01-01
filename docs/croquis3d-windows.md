# El croquis 3D en el PC

PinDesk Android dibuja en el espacio (`croquis3d/`). El PC lo abría solo para verlo; este
documento dice qué hace Android, qué se ha traído a Windows y en qué orden (24-dic-2026,
contra Android 0.289.0).

## Qué hace Android

| Parte | Qué hay | Dónde |
|---|---|---|
| Formato | `croquis3d/<id>.croquis.gz`: JSON de `Croquis` en gzip, sin lo que vale lo de fábrica. 40 unidades = 1 m, Z arriba | `Croquis3D.kt`, `Croquis3DAlmacen.kt` |
| Trazos | Puntos en el mundo, con presión, tiempo y perpendicular por punto; color, grosor, opacidad, luz | `Trazo3D` |
| Pinceles | Rotulador, listón, cuchilla y rodillo; punta con sección, marca dibujada, trama, luz; tintas guardadas | `Pincel`, `PuntaDelPincel`, `Tinta.kt` |
| Superficies | Una hoja a la vez: barrida, entre dos líneas (compuesta), bola, cilindro, cono, anillo | `Lamina3D`, `Esfera3D` |
| Dibujar | A mano sobre la hoja; parado, se endereza o se vuelve círculo; imán a las puntas; espejo | `Croquis3DControlador.tocar` |
| Editar | Elegir con la bolita; mover, girar, escalar, deformar, licuar; copiar; borrador fino y entero | `Croquis3DControlador`, `Croquis3DMando.kt` |
| Orden | Grupos que son a la vez capas; ocultar y enseñar | `Grupo3D`, `capaActiva` |
| Vistas | Congelar con o sin recorte; cubo de vistas; lente; realidad aumentada | `Vista3D`, `Croquis3DCubo.kt` |
| Aspecto | Fondo, pauta, sol, luna, luces, enfoque, pixelado | `Croquis` |
| Dentro | Imágenes y modelos (IFC, OBJ…) con sección y colores por tipo | `Imagen3D`, `Modelo3D` |
| Sacar | OBJ, HTML, imagen, hoja del proyecto | `ExportarObj.kt`, `ExportarCroquisHtml.kt` |

Android no tiene cotas ni «extruir» como tales en el croquis 3D: lo más parecido son la cuchilla
(una banda de pie) y la pauta de la hoja.

## Encendido (1-ene-2027)

`SE_EDITA` está en `true`: se crean con «+» → Más → Croquis 3D y se editan con el lápiz del riel o F2.

**Cuidado con el mismo croquis abierto en el móvil:** Android aún guarda al salir lo que tenía en
pantalla y pisa lo que le llegó del PC mientras tanto. Por eso, al cerrar la ventana, lo dibujado
aquí deja una copia en `croquis3d/copias/` del chat (las cinco últimas de cada croquis; no viajan).
Se recupera arrastrándola a un chat.

## Las tandas

### 1. Datos — hecha

`pindesk_sincro::croquis::Documento` guarda el croquis entero sobre el árbol JSON que conserva
cada número como estaba escrito. Leer y escribir sin tocar nada da el mismo texto, letra a letra;
cambiar un trazo no mueve los demás; los campos y las cosas que el PC no conoce se quedan.

Las muestras (`crates/pindesk-sincro/src/croquis/muestras/`) están hechas con el código de
Android: su `Croquis3DControlador` movido con gestos y el mismo `Json` de `Croquis3DAlmacen`,
compilados aparte. No las retoques a mano.

El PC no añade campos propios al formato: Android los tiraría al guardar.

### 2. Juntar — hecha

La fusión de Android (`Fusion.kt`, `fusion.rs` aquí) ya junta por el `id` de cada trazo y
propiedad a propiedad. `pindesk_sincro::croquis::juntar` la usa y arregla tres cosas:

1. Una lista que falta cuenta como vacía. Kotlin no escribe `"trazos"` cuando no queda ninguno y
   la fusión lo leía como «se borró la lista»: con cualquier cambio en el otro lado volvía todo.
   Cuando dirige la vuelta un Android 0.289, la suya sigue haciéndolo si fue el **móvil** quien lo
   borró todo; si fue el PC no, porque aquí se deja `[]` escrito. No se pierde nada, vuelve de más.
2. Los puntos y sus listas paralelas (`presiones`, `tiempos`, `normales`) salen del mismo lado.
3. Un grupo que un lado quitó por vacío vuelve si el otro le puso algo.

La sincronización la usa en `protocolo.rs` (`fusionar_archivo`) y en `nube/vuelta.rs`. Al guardar
con el croquis abierto, `pindesk_proyecto::lienzo_al_guardar` lee, junta y escribe los
`.croquis.gz` como los lienzos: cerrojo, turno de la sincronización, repaso al acabar la vuelta,
y a `sin-juntar/` lo que no se pueda juntar.

### 3. Edición básica — hecha

`pindesk_cad::croquis::mesa` es toda la lógica, sin ventana y con pruebas; `ventana3d/edicion.rs`
le pasa el ratón y las teclas, pinta encima y rehace la malla en otro hilo; `apps/pindesk`
(`croquis3d.rs`) pone de dónde se lee y cómo se guarda.

- **Crear**: «+» del chat → Más → Croquis 3D. Cada chat es un proyecto, así que vale para los dos.
- **Editar**: el lápiz del riel, o F2. Se guarda solo un segundo después del último cambio (más, si es
  enorme) y al cerrar; lo que llega de otro aparato entra sin cerrar la ventana (se mira cada dos segundos).
- **Solo se ven** los de dentro de un `.pindesk` pineado y los de una colección que este PC no
  puede editar.

| | |
|---|---|
| S | Elegir: clic, marco, Mayús suma. Arrastrar mueve; X, Y, Z lo atan a un eje; se puede escribir cuánto |
| L, R, C, P | Línea, rectángulo, círculo, a mano alzada. Clic a clic o arrastrando; `3.5` o `2x4` e Intro dan la medida |
| W, N | Cambiar de plano (suelo, frente, lado, la hoja del móvil); hacerlo pasar por un punto |
| Mayús, Ctrl | Derecho por un eje del plano; sin enganches ni rejilla |
| Ctrl+Z, Ctrl+Y, Supr, Ctrl+D, Ctrl+A, Ctrl+G, H | Deshacer, rehacer, borrar, duplicar, todo, agrupar, ocultar |
| Botón derecho, central, rueda | Girar, mover la vista, acercar. Clic derecho: el menú |

El plano de trabajo es de la ventana y no se guarda: elegirlo no le mueve al móvil su hoja.
Los rectángulos y círculos son un trazo cada uno, sin pulso; las líneas, un trazo por tramo.

### 4. Lo demás — hecha, menos las cotas

- **Extruir** (E, o el menú, con un trazo elegido): su copia arriba y los postes, en un grupo. El
  ratón o los metros escritos dicen cuánto. Son trazos corrientes: en el móvil se ven y se editan.
- **Girar** (G), **escalar** (K) y **reflejar** (J) lo elegido, con el ratón o con el número (`45`,
  `1.5`); X, Y y Z cambian el eje del giro. Giran también los modelos, las imágenes y los cuerpos.
- **El espejo del croquis** es el del móvil: con él puesto, lo que se dibuja en el PC sale también
  al otro lado. Se pone con dos clics, se deja de usar un rato y se quita desde el menú.
- **Capas**: las de Android son sus grupos. En el menú, «Dibujar en la capa» y «Capa nueva»; el
  panel de grupos las enseña y las esconde en la ventana, y H las oculta en el croquis.
- **Tinta**: las cuatro puntas, los seis materiales (con su trama pintada), lo que tapa, las cinco
  tintas de fábrica y las guardadas en el croquis. Una tinta del móvil con sección o marca
  dibujada a mano se usa y se guarda entera; aquí se pinta redonda.
- **Hojas**: del plano de trabajo, de un trazo (barrido), entre dos trazos, o una bola, un cilindro,
  un cono o un anillo. Hay una a la vez, como en el móvil: la nueva sustituye a la que hubiera y se
  lleva el espejo, que estaba trazado en ella. «Todo» y el marco no la eligen; un clic en su borde, sí.
- **Imágenes de referencia**: en el plano de trabajo. El fichero queda en `pins/`, donde las deja el
  móvil, a 2048 px de lado como mucho.
- **Modelos BIM** (IFC, Revit, OBJ): se leen como en el visor BIM y se guardan en
  `croquis3d/modelos/m-<hora>.malla`, el formato del móvil. Se ven con sus triángulos, los tipos
  apagados, los colores y la sección que se les puso allí. Mientras el fichero no llega, su caja.
- **Exportar** (Ctrl+E): la página web que se gira, con el visor del móvil, y el OBJ con su MTL. Las
  pruebas los comparan con lo que escribe el código de Android (`croquis/oro/`).
- **Medidas** de lo elegido (largo y caja) abajo, y medir entre dos puntos en metros (D).

Falta: borrador fino, deformar y licuar; mover el sol y las luces; cambiar desde el PC la sección,
los tipos y los colores de un modelo (se respetan los del móvil); y las cotas.

## Las cotas: qué hay que acordar con Android

El formato de 0.289 no tiene ni cotas ni texto. `Croquis` se lee con `ignoreUnknownKeys` y se
escribe entero desde sus campos: una lista que el móvil no conozca **desaparece la primera vez que
él guarda**. Dibujarlas como trazos sueltos tampoco vale: al mover la pared, la cota se quedaría
con el número de antes. Hay que pedirles, antes de escribir ninguna desde el PC:

1. Una lista nueva en `Croquis`, `cotas`, vacía de fábrica, y una clase con estos campos:

   | Campo | Qué es |
   |---|---|
   | `id` | Como el de los trazos: por él las junta la fusión |
   | `a`, `b` | Los dos puntos, en el mundo (`Pt3`) |
   | `deA`, `deB` | Opcional: a qué va cogido cada punto (`id` del trazo y número de su punto), para que siga al trazo |
   | `separacion` | `Pt3`: hacia dónde y a cuánto se aparta la línea de cota |
   | `texto` | Opcional: lo que se escribe en vez de la medida |
   | `color`, `grosor`, `grupo`, `oculto` | Como en un trazo |

2. Que la medida **no se guarde**: se calcula, a 40 unidades por metro, con dos decimales.
3. Qué pasa al borrar el trazo al que va cogida: lo propuesto es que se quede donde estaba.
4. Que girar, escalar, reflejar, agrupar, ocultar y deshacer la traten como una cosa más.
5. Que salga en su HTML y en su OBJ, o que se diga que no sale.
6. **El orden**: primero una versión de Android que la conozca, aunque solo la conserve y la pinte.
   Mientras quede en el grupo un móvil anterior, el PC no debería dejar ponerlas.

En el PC haría falta añadir `cotas` a las listas que junta `pindesk_sincro::croquis` y pintarlas.

## Los croquis muy grandes

Medido con `croquis_enorme` (5 000 trazos, 300 000 puntos, 25 MB de JSON), en milisegundos:

| | Antes | Ahora |
|---|---|---|
| Soltar un trazo | 336 | 1 |
| Que aparezca (la malla, en otro hilo) | 750 | 77 |
| Deshacer | 247 | 1 |
| Pintar lo elegido, con todo elegido | 111 | 11 |
| Elegir uno y su grupo | 396 | 81 |
| Cambiar de color todo | 2 719 | 1 012 |
| La malla al abrir | 716 | 335 |
| El texto al guardar | 309 | 48 |

Guardar sigue haciéndose en el hilo de la ventana, y ahí comprimir cuesta otros 190 ms: por eso se
espera más sin tocar nada cuanto más tarda (doce veces lo que tardó, de uno a ocho segundos). A partir
de 100 000 puntos los tubos llevan ocho lados y no dieciséis. No está medido lo que tarda en subir a
la gráfica en un equipo de verdad.

```sh
cargo test --release -p pindesk-cad --lib croquis_enorme -- --ignored --nocapture   # TRAZOS=20000
```

## Comprobar con el código de Android

```sh
PINDESK_CROQUIS_DEL_PC=<carpeta> cargo test -p pindesk-cad croquis_del_pc_para_android -- --ignored
```

deja croquis hechos en el PC para leerlos con `Croquis3DAlmacen` (o su `Json`) de Android.

Y para ver la ventana sin la app, con un guion que mueve el ratón (sirve con wine, con una
`d3dcompiler_47.dll` de verdad al lado: la de wine no entiende los sombreadores):

```sh
cargo run -p pindesk-cad --example croquis -- <croquis.gz> [guion.txt]
```
