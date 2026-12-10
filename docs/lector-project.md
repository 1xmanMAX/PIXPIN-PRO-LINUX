# Los archivos de MS Project con `lector-project`

Desde el 9-nov-2026 PinDesk para Windows ensena los originales de MS Project —`.mpp` de Project 98 a 2024, las
plantillas `.mpt` y el `.mpx`— como cronograma, con la misma Gantt que el `.xer` de Primavera y el `.xml` de
Project: la tabla con la EDT y, a su lado, la Gantt a la manera de MS Project (escala por dias, semanas o meses;
los dias no laborables del calendario del archivo en gris; las fechas junto a cada barra; los resumenes en
corchete; los hitos en rombo; lo critico en rojo; las flechas de los vinculos; la linea de hoy). Es el aspecto de
Android v0.196.0 (`94ff859c`).

Los lee `lector-project`, la libreria propia de PinDesk en Rust (`librerias/lector-project`, la misma que Android;
ver su `PROCEDENCIA.md` y `librerias/SINCRONIA.md`).

## Propia desde el 10-nov-2026: enlazada, sin DLL

Hasta el 10-nov-2026 la libreria era un porte de MPXJ, **LGPL-2.1+**: por eso iba aparte, como
`lector_project.dll` que `pindesk.exe` cargaba al vuelo con `libloading`, con su licencia, su aviso y sus fuentes
junto a la DLL. Android la **reescribio desde cero** (commits `fb4e43d2`..`a0143b94` de `PIXPIN_PRO_ANDROID`): un
equipo documento los formatos como hechos (`docs/formato-project/`, aqui tambien) y otro escribio el codigo solo a
partir de ese documento y de documentacion publica, sin leer MPXJ ni el lector anterior. Es **propietaria**, como
PinDesk (`LicenseRef-PinDesk-Propietaria`, ver su `LICENSE`).

Asi que ahora:

1. **Se enlaza.** `crates/pindesk-cronogramas` depende por ruta del nucleo
   (`librerias/lector-project/crates/lector-project`, sin dependencias y sin `unsafe`). La libreria sigue siendo su
   propio espacio de Cargo (el de la raiz excluye `librerias/`), para compilarse sola en Android, Apple y Wasm.
2. **Sin JSON de por medio.** `pindesk_cronogramas::lector_project` usa la API de Rust de la libreria:
   `lector_project::leer(bytes, Some(nombre))` da su `Proyecto` y `de_proyecto` lo pasa al `Proyecto` de la Gantt
   (el de siempre, con la misma forma).
3. **Fuera la DLL.** La entrega (`entrega.yml`, `Instalar.cmd`), la tienda (`tienda.yml`) y
   `herramientas/instalar.ps1` ya no compilan ni copian `lector_project.dll`, `lector_project-LICENSE.txt`,
   `lector_project-NOTICE.txt` ni `lector_project-fuentes.zip`; `Instalar.cmd` e `instalar.ps1` borran los de una
   instalacion anterior. `libloading` ya no es una dependencia y la LGPL ya no esta en `THIRD-PARTY-NOTICES.md`.

## Donde se usa

- `pindesk_cronogramas::lector_project::leer(bytes, nombre)`: lee con la libreria y pasa por `de_proyecto`. Un error
  de la libreria (`ErrorLectura`) es un `Fallo::NoSeLee` con su codigo (los `LP_ERR_*` de siempre) y su mensaje.
- `de_proyecto(&proyecto, nombre)`: las tareas visibles (sin la 0 ni las nulas), la EDT o el numero de esquema, las
  fechas, la duracion y la holgura en dias (con los minutos por dia, por semana y los dias por mes del archivo), el
  avance, las predecesoras con el ID de su fila y su relacion, el costo; y los **dias que no se trabajan** con la API
  de calendarios de la libreria (`calendario::Calendarios::es_laborable`, con la herencia, las excepciones y las
  semanas laborales: asi salen en gris los domingos, los feriados y no los sabados que se trabajan). Sin calendario
  del proyecto, sin libres (la Gantt sombrea sabado y domingo).
- `apps/pindesk/src/visor_obra.rs`: los `.mpp`, `.mpt` y `.mpx` van alli desde todos los caminos (tocar la burbuja
  del chat, «Abrir con PinDesk», el Explorador, la vista rapida con espacio, la bandeja) y estan en «Abrir con» de
  Windows (`pindesk_shell::abrir_con`; nunca se pide ser su programa predeterminado).

### El `.xer` y el MSPDI: primero los lectores propios

La libreria tambien lee el `.xer` y el MSPDI. Se mantienen **primero los lectores propios** de
`pindesk-cronogramas` y la libreria de reserva (si el propio no puede, `visor_obra` la prueba), porque con las
muestras:

- **MSPDI** (`muestras/casa.xml`): los dos dan lo mismo, tarea por tarea (nombres, IDs, niveles, fechas,
  duraciones, resumen, critica y predecesoras: `el_mspdi_por_la_libreria_dice_lo_mismo_que_el_lector_propio`). El
  propio va por `pindesk_docs::xml`, el lector sin DTD ni entidades de los Word.
- **XER** (`muestras/obra.xer`): las mismas actividades
  (`el_xer_por_la_libreria_trae_las_mismas_actividades`), pero el propio ensena el **codigo de actividad de P6**
  (`task_code`, «A1000») y la EDT como filas de resumen con su nombre, mientras que la libreria pone de codigo la
  ruta de la EDT («LP.EST») y calcula la duracion con el calendario de P6: en un `.xer` sin tabla `CALENDAR` (como
  la muestra) salen 0 dias. Por eso, con un `.xer`, la libreria no convierte en hito lo que dura 0 (en P6 el hito lo
  dice su tipo).

`las_muestras_publicas_se_leen` (con `PRUEBAS_MUESTRAS=<carpeta>`) apunta, de cada `.xer` y `.xml`, quien lo lee
(los dos, solo el propio, solo la libreria) y si dicen distinto numero de actividades: es la prueba para revisar esta
decision con muchas muestras.

### Cuando no se puede

| Que pasa | Que ve el usuario |
|---|---|
| Con contrasena, de una version de Project que no conoce, danado, sin tareas | Una pagina en el visor que lo explica (con lo que dijo la libreria, plegado) y el nombre de la barra abre «Abrir con…» |

**Panicos**: la libreria no entra en panico con un archivo malo (sus pruebas de archivos rotos y de mutaciones,
`tests/robustez.rs`, lo vigilan, tambien en 32 bits). `leer` la llama dentro de `catch_unwind` (un panico es
`LP_ERR_PANIC`), lo que vale en las compilaciones que desenrollan; el `release` de PinDesk es `panic = "abort"`, asi
que ahi la garantia es la de la libreria. `lo_que_no_se_lee_lo_dice_con_su_codigo` le pasa basura, vacio,
truncados y 200 mutaciones.

## Probar

```sh
cd librerias/lector-project
cargo test -j 2 --workspace                        # las pruebas de la libreria (LP_MUESTRAS=<carpeta> para las muestras)
cd ../..
cargo test -p pindesk-cronogramas -- --test-threads=1
# Las paginas para mirarlas (tambien .mpp de una carpeta):
PINDESK_OBRA_SALIDA=/tmp/paginas PINDESK_OBRA_EXTRA=/carpeta/con/mpp \
cargo test -p pindesk-cronogramas -- --ignored escribir_las_paginas
```

## Actualizar la copia

La libreria es la misma en los dos repositorios. Cuando cambie en uno, se copia al otro entera (sin `target/`) y se
apunta en `librerias/SINCRONIA.md` (que commit de cada lado). Si cambio el modelo (`modelo.rs`) o los calendarios,
revisar `de_proyecto` y pasar `cargo test -p pindesk-cronogramas`.
