# Integración: pasar Windows y Android a los lectores propios

Cubre el lector de Revit (`librerias/lector-rvt`); el de IFC tiene el suyo en `librerias/lector-ifc/docs/integracion.md`.
**Windows: hecho (9-nov-2026)**; Android, todavía no. Lo que sigue tras «Lo hecho en Windows» es el plan tal como se
escribió, con lo de antes del cambio.

## Lo hecho en Windows

- `crates/pindesk-bim/Cargo.toml`: `lector-rvt = { path = "../../librerias/lector-rvt/crates/lector-rvt", features =
  ["paralelo"] }`; fuera `rvt` (rvt-rs, git) de `Cargo.toml`, `Cargo.lock` y `deny.toml` (`allow-git`). Se enlaza
  estático: es código propio salvo `esquema.rs` y `niveles.rs` (Apache-2.0), cuyo aviso sigue en
  `THIRD-PARTY-NOTICES.md` (ahora con el texto del `NOTICE` de rvt-rs, porque esos dos archivos van en el
  ejecutable).
- **La conversión a 3D va directa, sin IFC** (`pindesk_bim::revit::de_revit` / `a_modelo3d`): `Revit::modelo()` y
  `Revit::geometria(Detalle::Medio)` al `Modelo3d`, en metros. Para que salga lo mismo que el IFC4 de `a_ifc`
  (lo que verá el móvil con `revitAIfc` y lector-ifc), la librería expone lo que usa su exportación:
  `ifc::{exportable, clase_ifc, nombres, es_ejemplar_simple, global_id}` (antes privados; cambio en la librería). Una
  prueba (`crates/pindesk-bim/tests/revit.rs`) compara el camino directo con el del IFC: los mismos tipos, nombres,
  claves (los GlobalId del IFC), niveles, cajas y triángulos. Por qué directo: el IFC escribe todos los puntos en
  decimal y luego se vuelven a leer, y el texto entero está en memoria a la vez que el modelo; directo se ahorra esas
  dos pasadas y ese pico. El búfer `LRVM` no se usó: el visor (`Modelo3d`, PX3D) no tiene instancias, así que se hornea
  igual cada ejemplar (`GeometriaModelo::mundo`).
- **Familias `.rfa`**: se abren (`se_abre`, «Abrir con», la vista rápida del Explorador). Se dibuja lo que iría al
  IFC; si una familia no tiene nada así, sus formas (lo que no es un tipo ni de una vista) y, si tampoco, la geometría
  de su primer tipo. La clase de una familia sale de su categoría de `PartAtom`.
- **Sigue en otro proceso** (`pindesk.exe --bim-convertir`, con la caché de `cache/bim/`, ahora `<clave>-lp1.px3d`
  para no reusar los PX3D de rvt-rs/ifc-lite).
- **La ficha (nivel 1)**: `pindesk_bim::revit::ficha(ruta)` (versión, build, proyecto o familia, categoría, nombre del
  proyecto, trabajo compartido, miniatura PNG). En la app, `apps/pindesk/src/ficha_revit.rs` la recuerda por ruta,
  saca la miniatura a un PNG temporal y la usan: las miniaturas (`miniaturas.rs` lee la de Revit para un `.rvt`/`.rfa`),
  la fila del archivo en la burbuja del chat («389 kB RFA · Familia de Revit 2024 · Furniture», con la miniatura en el
  sitio del icono), la fila, la rejilla y la previa de la ficha del chat (la vista rápida de la isla: la miniatura con
  el nombre y la ficha debajo) y el visor 3D mientras abre.
- **Aviso de versión**: antes de convertir, si la versión no está en `lector_rvt::VERSIONES_SOPORTADAS` (2016–2027,
  constante nueva en la librería) o no se supo, el visor lo dice mientras abre y lo deja en el error; se intenta igual.
- **Niveles**: los del modelo que son plantas (`NivelModelo::planta != Some(false)`), en el panel de niveles del visor.
  **Vistas y hojas**: el visor no tiene dónde ponerlas (`ventana3d` no tiene lista de vistas), así que no se enseñan.
- La copia de Apple (`apple/nucleo/pindesk-bim`) sigue con rvt-rs.

## Novedades del 10-nov-2026: la escena

`lector_rvt::Revit::escena(detalle)` (o `dibujar`, que entrega de a un elemento) da lo que se dibuja ya listo: cada
elemento con su clase IFC como la escribe el esquema, nombre, familia, tipo, categoría, nivel y GlobalId, y su malla
en metros partida por material, con el color y la transparencia de cada uno; `ElementoEscena::aristas(30.0)` da sus
aristas sin repetir. Es lo mismo que hace a mano `pindesk_bim::revit::a_modelo3d`, pero con lo que ahora sabe la
librería y `a_modelo3d` no usa: los materiales por cara (el vidrio de una ventana aparte del marco: antes la ventana
entera salía del color de su primer material o del de su clase), lo que no es obra fuera, y las familias.

Al dibujar los modelos salieron fallos que las cajas no enseñaban y que están arreglados en la librería (los dos
caminos, el directo y el del IFC, los heredan sin tocar nada): caras mirando al revés, las caras de referencia de los
muros tapando puertas y ventanas, vigas dibujadas dos veces, masas y modelo analítico dibujados como obra, patas y
bañeras deformadas, el haz de las luminarias como esferas de metros. Ver `librerias/lector-rvt/verificacion/README.md`.

Para pasar `pindesk-bim` a la escena (no está hecho: `crates/pindesk-bim` no es de la librería):

```rust
let escena = r.escena(Detalle::Medio).map_err(|e| e.to_string())?;
for e in &escena.elementos {
    let el = c.elemento(e.clase_ifc, &e.nombre);
    c.poner_clave(el, &e.global_id);
    for p in &e.piezas {
        let puntos: Vec<[f64; 3]> = p.posiciones.iter().map(|q| q.map(f64::from)).collect();
        c.malla(el, &puntos, None, &p.indices, p.color);
    }
    if let Some(k) = e.nivel { de.push((el, k as u32)); }
}
// niveles: escena.niveles (nombre, cota en metros, global_id)
```

## Lo que le toca a Android

1. `herramientas/pixpin-cad-android` copia `crates/pindesk-bim` (`traer-del-pc.sh`): ahora tiene que copiar también
   `librerias/lector-ifc` y `librerias/lector-rvt` y apuntar las rutas de la copia de `pindesk-bim` a ellas; quitar
   `rvt` e `ifc-lite-processing` de su `Cargo.toml`/`Cargo.lock`; en Android, `lector-rvt` sin `paralelo` (o con
   `Limites::hilos` = 1) para cuidar la memoria.
2. `PlanoNativo.revitAIfc` → `lector_rvt::Revit::abrir_archivo(..)?.a_ifc(Detalle::Medio)` (o `convertir3d`, que ya
   da el PX3D directo). Los GlobalId de los dos caminos son los mismos, así que los marcadores viajan.
   **Desde el 10-nov-2026 conviene el directo**: `Revit::escena(Detalle::Bajo)` al `Modelo3d` (el código de arriba),
   sin escribir ni volver a leer un IFC de decenas de megas. Hoy `pixpin-cad-android` va por el IFC
   (`bim::revit_a_ifc` y `de_ifc`): funciona y con esta versión ya lleva los colores por material (cada conjunto de
   caras con su estilo), pero una familia `.rfa` suelta daba un IFC sin productos (ahora lleva sus formas) y un
   proyecto de 34 MB pasa por 21 MB de texto. Con `Detalle::Bajo` (22,5°), que es el del teléfono.
3. `.rfa`: `ModoDePaso.kt` y `LectorDePlanos.esRevit` abren también las familias. Un Revit anterior a 2016 da
   `Error::VersionNoSoportada` (el mensaje lo dice); su ficha y su miniatura sí se leen.
4. Las fichas del chat: `pindesk_bim::revit::ficha` por JNI o `lrvt_*` de `liblector_rvt.so` (versión, categoría,
   proyecto, miniatura), como en el PC.
5. La caché: un PX3D hecho con rvt-rs no debe valer (el PC usa el sufijo `-lp1`).
6. El aviso Apache-2.0 de los dos archivos adaptados (`librerias/lector-rvt/NOTICE`) en los avisos de la app.

## Revit antes del cambio

### Windows

- `crates/pindesk-bim` depende de **rvt-rs** (`rvt`, git, rev `120e2f9`, Apache-2.0). `se_abre("rvt")`;
  `convertir_fichero(ruta)` → `revit_a_ifc(ruta)`: `RevitFile::open`, `RvtDocExporter` en modo `Scaffold` con
  `WalkerLimits::default()`, `saved_meshes::attach` (las mallas guardadas de muebles, puertas y ventanas) y
  `write_step` → un IFC4 en memoria → `de_ifc` (ifc-lite) → `Modelo3d` con sus niveles (`niveles::de_ifc_con`, del
  IFC).
- La app (`apps/pindesk/src/modelo_bim.rs`) lo corre en **otro proceso** (`pindesk.exe --bim-convertir <modelo>
  <caché>`) para que un archivo roto solo tumbe a ese proceso, y guarda el resultado en `<raíz>/cache/bim/` (16 como
  mucho).
- Solo `.rvt`: `.rfa` no se abre (`se_abre` mira `ifc | rvt`). Las fichas del chat solo le ponen color a la extensión
  (`pindesk-ui/src/color_de_extension.rs`: `rvt`, `rfa`); no hay miniatura, ni versión, ni nada del archivo antes de
  convertirlo entero.

### Android

- La app **no lee Revit en Kotlin.** `herramientas/pixpin-cad-android` (Rust, JNI `com.forge.pixpin.planos.PlanoNativo`)
  lleva una copia de `pindesk-bim` en `src/pc/bim/mod.rs` con la misma dependencia (`rvt`, rev `120e2f9`).
  `PlanoNativo.convertir3d(entrada, salida)` deja el `Modelo3d` del PC (PX3D) y `PlanoNativo.revitAIfc(entrada,
  salida)` un IFC4 para el croquis 3D, los dos en el proceso de los planos (`LectorDePlanos.kt`, `MODO_REVIT`, con
  caché y un tiempo máximo de 600 s).
- `ModoDePaso.kt`: `.rvt` abre el visor 3D. `LectorDePlanos.esRevit` mira `.rvt`; `.rfa` no se abre.
  `Croquis3DActivity.kt` tiene un mensaje para cuando no se puede («en Revit, Archivo → Exportar → IFC»).
- Las fichas (`ColorDeExtension.kt`, `FichaDelChat.kt`) solo pintan `rvt` / `rfa` de un color.
- `docs/guia.md` de Android todavía dice «No se leen DWG, RVT ni DXF».

## Qué cambia con lector-rvt

Desde la fase 2 (9-nov-2026) lector-rvt saca el modelo, la geometría y un IFC4 propios (ver
`librerias/lector-rvt/README.md`): **puede reemplazar a rvt-rs** en la conversión a 3D. Es de 4 a 7 veces más rápido y
usa de 2 a 6 veces menos memoria en los mismos archivos, lee de 2016 a 2027 (rvt-rs solo dibuja 2023-2026) y da los
elementos de categoría, tipo, familia, nivel y parámetros. En caja de geometría contra las exportaciones de Revit queda
algo por debajo de rvt-rs en tres archivos (ver `verificacion/README.md`), porque tesela el B-rep en vez de usar la
caja del registro.

### Fase 1: lo que se ve antes de abrir

Sin cambios respecto del plan anterior: versión, build, familia o proyecto, categoría (`PartAtom`), worksharing y
miniatura en menos de 2 ms y 3 MB, en el hilo de las fichas (Windows: `pindesk_bim::revit::ficha(ruta)` con el crate
`lector-rvt` por ruta; Android: `liblector_rvt.so` o la dependencia en `herramientas/pixpin-cad-android`).

### Fase 2: la conversión a 3D con lector-rvt

**Windows** (`crates/pindesk-bim`; hecho el 9-nov-2026 por el camino 2, ver «Lo hecho en Windows»):

1. `revit_a_ifc(ruta)` pasa a `lector_rvt::Revit::abrir_archivo(ruta)?.a_ifc(Detalle::Medio)` y el resto sigue igual
   (el IFC4 va a `de_ifc`). Se puede dejar rvt-rs detrás de una opción un tiempo y comparar los dos IFC con los mismos
   scripts de `verificacion/`.
2. Mejor: saltarse el IFC. `Revit::modelo()` y `Revit::geometria()` dan directamente lo que `Modelo3d` necesita
   (niveles con su cota, elementos con categoría, nivel y parámetros, mallas por tipo con sus ejemplares); el búfer
   `LRVM` es el formato para subirlo a la GPU con instancias.
3. Se mantiene el proceso aparte (`pindesk.exe --bim-convertir`): lector-rvt no entra en pánico con archivos rotos
   (mutaciones), pero un archivo enorme sigue siendo memoria; `Limites::hilos` la acota.
4. `se_abre` puede incluir `rfa`: una familia da su geometría (sus `FamilySymbol` con su `GElement`).
5. Cuando se quite rvt-rs: borrar su sección de dependencias de `THIRD-PARTY-NOTICES.md`, no la de los archivos
   adaptados (`esquema.rs`, `niveles.rs`) ni el `NOTICE` de la librería.

**Android**: `LectorRvtNativo.ifcRuta(ruta, salida, detalle)` deja el IFC4 para el croquis 3D (lo que hoy hace
`PlanoNativo.revitAIfc` con rvt-rs), o `mallaRuta(ruta, detalle)` da el búfer `LRVM` para dibujar sin IFC. En Android
sin la feature `paralelo` (o con `hilos: 1`) para cuidar la memoria.

**Web/Wasm**: `lrvt_json(doc, LRVT_JSON_MODELO)` y `lrvt_mesh_buffer` funcionan igual (probado en Node 22).

## Cómo se verifica el cambio

- En la librería: `cargo test` (sintético y mutaciones) y, con muestras,
  `LECTOR_RVT_CARPETA=… cargo test --release -p lector-rvt -- --ignored carpeta`.
- Contra rvt-rs: `librerias/lector-rvt/verificacion/README.md` (1367 de 1368 puntos en 18 archivos).
- En la app: que la ficha de un `.rvt` y de un `.rfa` muestre la misma versión que da hoy `rvt-info` de rvt-rs, y que
  la conversión directa dé lo mismo que el IFC4 (`crates/pindesk-bim/tests/revit.rs`).

## Riesgos

- Archivos de trabajo compartido reales, de Revit 2016-2022 y de la nube (`IsSingleUserCloudModel: True`) no están
  en el corpus: el nivel 1 debería valer (el bloque `Clave: valor` es el mismo desde 2016), pero no está medido.
- Los niveles son heurísticos; si un archivo da niveles raros, la app debe preferir los del IFC.
- lector-rvt usa `miniz_oxide`, que ya está en el árbol de dependencias de la app (por `flate2`): no suma peso.
