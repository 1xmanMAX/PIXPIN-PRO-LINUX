# El formato de Revit (.rvt / .rfa), como lo lee lector-rvt

Autodesk no publica el formato de Revit. Esto es lo que lee `librerias/lector-rvt` (9-nov-2026, fase 2: el grafo de
objetos, los elementos, los parámetros, las vistas, los materiales, la geometría y el IFC), de dónde salió cada cosa y
qué queda sin saber. Todo lo medido se midió sobre archivos públicos (ver «Corpus»).

## Créditos

- **rvt-rs** (<https://github.com/DrunkOnJava/rvt-rs>, Griffin Long y colaboradores, Apache-2.0, revisión `120e2f9`,
  la misma que usa `crates/pindesk-bim`). Casi todo lo que se sabe del interior de un Revit se aprendió de su código
  y su documentación (`docs/`, `reports/`), que a su vez acreditan a STE1200, puzzbobb, rosejn, ahzs645/reviter y la
  discusión #112 de rvt-rs. Dos archivos de lector-rvt adaptan su código y conservan el aviso Apache-2.0:
  `esquema.rs` (la gramática de `Formats/Latest`, de `src/formats.rs`) y `niveles.rs` (el bloque de nombre y cota,
  de `src/partition_level_records.rs`). El resto es código propio escrito a partir de los hechos que se listan
  abajo; de sus informes `reports/element-framing/` vienen, sin copiar código, la cadena de cabeceras de las
  particiones (RE-35, RE-136, RE-140), las etiquetas de clase (RE-76, RE-133), la regla de la copia actual (RE-145) y
  varias constantes de categoría. La lectura genérica de los objetos con el esquema, el cuerpo y el gráfico de cada
  elemento, la geometría, los parámetros, las vistas y el IFC son medida propia. Los avisos están en `librerias/lector-rvt/NOTICE` y en `THIRD-PARTY-NOTICES.md`.
- **[MS-CFB]** (Microsoft Open Specifications, «Compound File Binary File Format»): el contenedor. `cfb.rs` está
  escrito desde la especificación; no viene del crate `cfb` que usa rvt-rs ni del CFB de `lector-project` de Android
  (que es LGPL).
- RFC 1951 (DEFLATE), RFC 1952 (gzip), APPNOTE.TXT de PKWARE (ZIP), la especificación de PNG del W3C.
- `BuiltInCategory.OST_Levels = -2000240`, de la API pública de Revit.
- No se usó código GPL ni LGPL.

## El contenedor

Un Revit es un archivo compuesto OLE2 ([MS-CFB]): firma `D0 CF 11 E0 A1 B1 1A E1`, versión 3 (sectores de 512) o 4
(4096), FAT, mini FAT (flujos de menos de 4096 bytes en sectores de 64) y un directorio en árbol. Los flujos:

| Flujo | Qué es | Comprimido |
|---|---|---|
| `BasicFileInfo` | versión, build, rutas, GUID, idioma, worksharing | no (UTF-16LE + binario) |
| `PartAtom` | familias: Atom XML con título, categoría, OmniClass, parámetros y tipos | no (UTF-8) |
| `ProjectInformation` | proyectos: un ZIP con un `…project.xml`, el mismo Atom | ZIP (DEFLATE) |
| `RevitPreview4.0` | la miniatura: cabecera de Revit (empieza con `62 19 22 05`, ~300 B) y un PNG | no |
| `Contents` | cabecera con la misma firma que la miniatura | — |
| `TransmissionData` | rutas de vínculos (UTF-16LE) | no |
| `Formats/Latest` | el esquema: las clases C++ con las que se guardan los objetos | gzip en páginas |
| `Global/Latest` | el documento | gzip en páginas, 8 B delante |
| `Global/ElemTable` | el índice de ElementId | gzip en páginas, 8 B delante |
| `Global/PartitionTable` | los subproyectos (worksets) | gzip, 8 B delante |
| `Global/History`, `Global/ContentDocuments`, `Global/DocumentIncrementTable` | historial y contenido | gzip en páginas |
| `Partitions/NN` | los elementos: uno por subproyecto y otros internos | cabecera de ~44 B y de 3 a 900+ miembros gzip |

En una familia hay una o dos particiones (`Partitions/67` en 2024: el número sube con la versión); en un proyecto,
varias (`Partitions/0…`, `46…65`).

## Lo comprimido

- **gzip sin cola.** Cada miembro empieza con una cabecera gzip normal (`1F 8B 08`, 10 bytes y los campos que digan
  sus banderas) pero Revit no siempre escribe la cola (CRC32 + ISIZE). lector-rvt salta la cabecera a mano y
  descomprime el DEFLATE crudo; la cola, si está, no se exige. *(rvt-rs, `compression.rs`.)*
- **Varios miembros.** Después de cada miembro se busca la firma del siguiente desde donde terminó (rvt-rs prueba
  cada firma del flujo; en los 18 archivos da lo mismo, byte a byte).
- **Páginas con suma de comprobación.** `Partitions/*`, `Formats/Latest` y los `Global/*` de la tabla se guardan en
  páginas de 65 249 bytes: 64 896 de datos y 353 de suma de comprobación al final de cada página completa; la última,
  corta, va entera. Hay que quitar esas colas antes de descomprimir. *(rvt-rs `compression.rs`, que lo atribuye al
  análisis del cargador de ODA de ahzs645/reviter y a la discusión #112.)* lector-rvt no comprueba la suma.

## BasicFileInfo

Dos partes:

1. Binaria: un `u32` (la versión del bloque: 10 en 2016, 14 en 2024) y cadenas UTF-16LE con su largo en unidades
   (`u32`) delante, mezcladas con campos de un byte, por lo que lo que sigue puede quedar en posición impar. En 2019+
   la primera cadena es el año (`2024`) y la segunda el build; en 2016-2018, `Autodesk Revit 2016 (Build: …)`.
2. Un bloque de texto `Clave: valor` en UTF-16LE separado por CRLF, que empieza siempre con `Worksharing:`. Las
   claves vistas: `Worksharing` (`Not enabled`, o el papel en un modelo compartido), `Username`, `Central Model
   Path`, `Format` (2019+) o `Revit Build` (2016-2018), `Build`, `Last Save Path`, `Open Workset Default`, `Project
   Spark File`, `Central Model Identity`, `Locale when saved`, `All Local Changes Saved To Central`, `Central model's
   version number corresponding to the last reload latest`, `Central model's episode GUID …`, `Unique Document
   GUID`, `Unique Document Increments`, `Model Identity`, `IsSingleUserCloudModel` (2019+), `Author` (2019+),
   `ClientAppName` (2021+). *(rvt-rs, `basic_file_info.rs`.)*

Dos rarezas: `IsSingleUserCloudModel` guarda su valor como texto de un byte terminado en NUL (`False\0`) dentro del
texto ancho, lo que corre la alineación de lo que sigue; y el CRLF del final es de un byte (`0D 0A`), que leído como
una unidad ancha es `U+0A0D`. lector-rvt camina el bloque en orden: encuentra la primera clave por sus bytes (en
cualquier alineación), y tras cada «`: `» mira si viene un `True\0`/`False\0` de un byte. (rvt-rs, en cambio,
decodifica las dos alineaciones y elige.)

## PartAtom y ProjectInformation

Una entrada Atom (`http://www.w3.org/2005/Atom` con el espacio `urn:schemas-autodesk-com:partatom`): `title` (el
nombre del documento), `id`, `updated`, `A:taxonomy`, `category` con `term` y `scheme` (`std:oc1` = OmniClass,
`adsk:revit:grouping` = la categoría de Revit: `Furniture`, `Doors`…), `link/A:design-file` (archivo, producto,
versión), `A:features/A:feature/A:group` con los parámetros (cada uno, un elemento con `displayName`, `type`,
`typeOfParameter`, `units` y el valor como texto) y, en las familias, `A:family` con `A:variationCount` y un `A:part`
por tipo con sus valores. En los proyectos el mismo Atom va dentro de `ProjectInformation`, un ZIP de una entrada
cuyo nombre es una ruta temporal de quien guardó (no se expone). *(rvt-rs, `part_atom.rs` y
`project_information.rs`.)*

## La miniatura

`RevitPreview4.0`: la cabecera de Revit y un PNG. Se busca la firma PNG y se recorren los trozos hasta `IEND`; lo que
sigue se descarta. 128×128 en todas las muestras. *(rvt-rs, `reader.rs`.)*

## Global/ElemTable

Tras descomprimir: `u16` (la etiqueta de la clase `ElemTable` en el esquema), `u32` con el número de registros en
`0x02`, y los registros desde `0x06`:

| Versiones | Registro | Campos |
|---|---|---|
| hasta 2023 | 28 B | `u32 id`, `u32 id`, 16 B, `u32 dueño` |
| 2024 en adelante | 40 B | `u64 id`, 12 B, `u64 id`, `u64 dueño`, `u32` |

El dueño sin valor es todo `0xFF` (proyectos) o `0` (familias); los ids suben estrictamente. *(rvt-rs,
`elem_table.rs`, que lo atribuye a STE1200 y puzzbobb.)* lector-rvt elige la disposición por la versión y la
comprueba con los ids crecientes.

## Formats/Latest (el esquema)

Clases separadas por un `u16` cero: nombre con largo `u16`, referencia a la base (`u16`; con el bit 15, la base se
define ahí mismo), `u32` versión, `u32` número de campos, los campos (nombre con largo `u32` y un tipo) y una lista de
GUID. La etiqueta de cada clase es su orden de definición desde 12. *(rvt-rs `formats.rs`, STE1200, discusión #112;
adaptado en `esquema.rs`.)* De ahí sale, por ejemplo, la etiqueta de `Plane` que marca la cota de los niveles.

## Niveles

En los proyectos de 2023 a 2026, cada `Level` tiene en su partición un bloque: el ElementId del dueño (`u64`; `u32`
en 2023), 56 (28) bytes `0xFF`, tres bytes (`0|1`, 0, 0), el largo del nombre y el nombre en UTF-16LE, y más
adelante `05 00 00 00` + la etiqueta de `Plane`, con la cota en pies 55 bytes después, repetida (con los 24 bytes de
antes) un poco más allá. *(rvt-rs `partition_level_records.rs`, RE-24, RE-51 y RE-107; adaptado en `niveles.rs`.)*
Ese bloque lo tienen también otros elementos (en el proyecto de 2024, diez que se llaman «1» a «13» a 4 ft), así que
lector-rvt además exige que el dueño sea un nivel: su registro lleva la categoría `OST_Levels` como `i64` 0x12 bytes
(2024+) o 0x0e bytes (2023) después del id. Esa comprobación es propia (rvt-rs decodifica el registro entero).

## El grafo de objetos (las particiones)

*Fase 2 (9-nov-2026). Medido aqui sobre los 40 archivos del corpus; lo que viene de rvt-rs se dice.*

### Los registros

Cada `Partitions/NN` descomprimido es una sucesion de registros con la misma forma:

```text
id      u32 (2016-2023) o u64 (2024+)   el ElementId
[suma]  u32                              solo en los cuerpos (no se comprueba)
tam     u32                              bytes del objeto
objeto  tam bytes: u16 etiqueta de su clase y sus campos
eco     u32                              tam otra vez
```

En orden: la cadena de **cabeceras** (un `ElementHeader` por elemento del documento), un preambulo corto, la cadena de
**cuerpos** (el objeto del elemento: `FamilyInstance`, `SWall`, `Level`…) y la de **graficos** (su `GElement`, o un
`SerializedDummy` si no dibuja nada). Despues, por cada familia cargada, otra vez cabeceras, cuerpos y graficos de su
propio documento, con ids que no estan en `Global/ElemTable` (`grafo::cadena` los numera como documentos 1, 2…).
La cadena de cabeceras con su ElementId y su eco la midieron STE1200, jakobhirn-bit y puzzbobb (discusion #112 de
rvt-rs; RE-35, RE-136, RE-140); que la «cola de 16 bytes con bandera `0`/`0x0100_0000`» son en realidad los ultimos
campos del `ElementHeader` (tres mapas vacios y un bool) y el eco, que el cuerpo y el grafico van en sus propias cadenas
y la forma comun de las tres es medida propia. En los 40 archivos, la cadena de cabeceras del documento tiene exactamente
un registro por id de `Global/ElemTable` (7904 en `rac2016`, 8417 en `rac2027`).

**El documento va primero y entero** (11-nov-2026): los registros del documento del archivo son el principio del flujo
descomprimido, y los de las familias cargadas vienen detras y nadie los lee. En las 22 muestras con modelo (2016 a 2027)
el documento ocupa de un 17 % a un 100 % de la particion (382 de 796 MB en total; 66 de 127 MB en un proyecto de
estructuras de 27 MB): `grafo::cadena::Frontera` sigue la cadena mientras se descomprime y `Revit::inflar_documento` deja
de descomprimir en la primera cabecera que viene despues de un cuerpo. Entre las cabeceras y los cuerpos hay un preambulo
que no es un registro; puede parecer el principio de uno enorme (un tamano de gigas con una etiqueta que vale), y por eso
lo que diga medir mas de 64 MB no se espera.

Si un elemento esta en varias particiones, vale la copia de la de numero mas alto (rvt-rs, RE-145: donde las copias
difieren, la ultima es la actual en 1518 de 1522 casos). En los archivos sin trabajo compartido del corpus las particiones
**no** son subproyectos (Core Interior tiene 8 particiones y un subproyecto).

### Leer un objeto con el esquema

`Formats/Latest` da cada clase con su base y sus campos (nombre y tipo; `esquema.rs`). Un objeto es la etiqueta de su
clase y los campos de la clase y de sus bases **desde la base**, sin nombres ni etiquetas de campo (`grafo::objeto`):

| Tipo (clase, modificador) | En el registro |
|---|---|
| `0x01` bool | 1 byte |
| `0x02` | 1 byte (rvt-rs lo da como `u16`; medido: 1) |
| `0x03` | 2 bytes |
| `0x04`, `0x05` u32, `0x06` f32, `0x07` f64, `0x0b` u64, `0x09` GUID | little-endian, 4/4/8/8/16 bytes |
| `0x08` con `0x60`: cadena | `u32` largo en unidades UTF-16 y el texto |
| `0x0a`: referencia a clase | `u16` etiqueta |
| `0x0e` con `0x00`: objeto por valor | los campos de esa clase, en linea, sin etiqueta. `ElementId` es un `Identifier`: `u32` hasta 2023, `u64` desde 2024 |
| `0x0e` con `0x01`/`0x02`: puntero | `u32` identidad: `0` nulo; `1` el documento y `2` la raiz (referencias); `0xFFFFFFFF` objeto nuevo sin compartir y otro numero no visto, objeto nuevo compartido: los dos con la `u16` de su clase detras. Un numero ya visto es ese objeto |
| `0x0e` con `0x03`: referencia debil | solo el `u32` (puede nombrar un objeto definido despues; se resuelve al final) |
| `0x0d`: contenedor | su tipo interior |
| modificador `0x10`: arreglo fijo | `cuenta` elementos, sin largo |
| modificador `0x50`-`0x54`: mapa o conjunto | `u32` entradas y las entradas |
| bit `0x2` en los bytes altos de la palabra de tipo | **no se guarda** (2027: `GeomTable.m_cacheIsCurrent`) |

**El cuerpo de un objeto apuntado no va donde esta el puntero**: los objetos nuevos se leen en cola (primero en anchura)
despues de todos los campos del objeto raiz. La prueba de que una lectura es buena es que termine justo en el eco.
Resultado (`lrvt-dump censo`): **4 590 961 de 4 591 103 objetos (99,997 %)** de los 40 archivos, 2016 a 2027, leidos
enteros; los 142 que faltan son almacenamiento extensible (`DataStorage`, entidades ES colgadas de `ProjectInfo`,
`Family`, `Level`…): su clase se nombra por GUID, con un esquema que no esta en `Formats/Latest`. Como la raiz se lee
antes que lo apuntado, una lectura parcial (`leer_parcial`) conserva todos los campos propios del elemento.

### El elemento

- **Cabecera** (`ElementHeader`): `m_regenHistory` (mapa), `m_categroryId` (la categoria: negativa = `BuiltInCategory`,
  positiva = una subcategoria `CategoryElem`), `m_familyId`, `m_ownerViewId` (anotaciones), `m_designOptionId`,
  `m_unplacedOwnerId` (el grupo que lo contiene: lo que rvt-rs llamo «contenedor en +0x32»), `m_miscId`, `m_viewRules`
  (lo que rvt-rs llamo «tipo de colocacion»), `m_abFlags4Bytes`, `m_classDef` (la clase del cuerpo), `m_pBBox` (un
  `Outline`: la caja en pies) y `m_parents` (`ElementParents`: las listas de padres que rvt-rs leia como «listas de
  referencias»).
- **Cuerpo**, base `Element`: `m_pParamValueSet{Double,Int,AString,ElementId}`, `m_id`, `m_assocLevelId` (el nivel),
  `m_createdPhaseId`, `m_demolishedPhaseId`, `m_designOptionId`…
- **Nivel de lo que no lo guarda** (11-nov-2026): una viga (`FamilyInstance` de `OST_StructuralFraming`), una losa de
  cimentacion o algo modelado en sitio no tienen `m_assocLevelId`; tienen `m_assocSketchPlaneId`, el `SketchPlane`
  sobre el que se dibujaron. Ese plano dice sobre que referencia esta (`m_oPlaneRef.m_datumPlaneId`: un `Level`, un
  plano de referencia o una rejilla) y donde (`m_oTrf.m_or`). Si la referencia es un nivel y el plano esta a su altura,
  ese es el «nivel de referencia» que ensena Revit (863 de las 942 vigas de la muestra de estructuras). Un plano que
  nombra un nivel pero esta a otra altura (el de una luminaria colgada) no dice de que nivel es el elemento.
  `FamInstStructuralAttachment.m_levelReferenceId` no es eso: son los niveles a los que se atan los extremos.
- **Plantas**: en un proyecto de estructuras los niveles del acero («L2 TOS») tienen `m_isBuildingStory` en falso y las
  plantas son otras («L2»): `Modelo::planta_de` da la planta mas cercana en altura.
- **Nombre** segun la clase: `Symbol.m_symbolInfo.m_name` (tipos), `FamilyBase.m_name` (familias),
  `DBView.m_viewName` (vistas), `DatumPlane.m_text` (niveles y rejillas), `Material.m_name`,
  `ParamElem*.m_pParamDef.m_caption`, `CategoryElem.m_pCategory.m_name`; los locales, su parametro `ROOM_NAME`.
- **Tipo** de un ejemplar: `FamilyInstance.m_masterSymbolId`, `VWall.m_WallAttributesId`, `Floor.m_floorAttributesId`,
  `RbsCurve.m_idType` (tuberias y conductos), `m_attrId`… La familia de un tipo: `FamilySymbol.m_familyId`.
- **Ejemplar de familia**: `m_hostId` (el anfitrion), `m_pInstanceInfo` (`InstInfoBase`: `m_Trf` y `m_symbolId`),
  `m_scheduleOnlyLevelId` (el nivel de los ejemplares de MEP), `FamInstDoor.m_doorNumber`…
- **Nivel**: `DatumPlane.m_text` y la cota en el origen de su `m_pSurface` (un `Plane`); `Level.m_isBuildingStory`. Los
  niveles con `m_unplacedOwnerId` son copias dentro de un grupo.
- **Fases**: `ProjectPhase`. **Subproyectos**: `Global/PartitionTable` es un objeto `PartitionTable` (etiqueta al
  principio): `m_set` de `Partition` (`m_id`, `m_name`, `m_PGuidValue`, `m_type`, `m_deleted`).
- **Categorias**: el archivo no guarda los nombres de las integradas; `elementos::categorias` tiene las comprobadas.

Contra las exportaciones IFC de Revit (el `Tag` de cada producto es el ElementId): Core Interior y los cuatro RE1, 1381
productos: existe 1381/1381; categoria compatible con la clase IFC 1269/1271 (las 2 son aberturas); nivel 1118/1121;
familia 602/602; tipo 1170/1173 (los 3 son tableros con nombre propio en la exportacion); plantas 23/23 (nombre y cota).

### Parametros

Valores: los `m_pParamValueSet*` del elemento (mapas de `ParamValue*`: `m_paramId`, `m_value`) y, en familias,
`FamilyParams.m_params` (`NamedParam`: `m_paramId`, `m_value`, `m_int`, `m_str`, `m_elemId`) de
`FamilySymbol.m_pParams` y `FamilyInstance.m_pInstParams`. Definiciones: `ParamElem*` (`ParamElemExternal` = compartido,
GUID en `m_externalParamKey.m_guidValue`, que es el GUID con sus tres primeros campos en little-endian;
`ParamElemFamily`; `ParamElem`), con `m_pParamDef.m_caption` (nombre), `m_specTypeId` (`autodesk.spec.aec:length-1.0.0`)
y `m_groupTypeId`; `ParamBinding` (`m_paramId`, `m_categoryId`, `m_elemOrSymbol`) liga los de proyecto a sus
categorias. Los nombres de los integrados (`BuiltInParameter`) no estan en el archivo: `parametros::INTEGRADOS` tiene los
comprobados por su valor (`FAMILY_HEIGHT_PARAM` −1001300, `FAMILY_WIDTH_PARAM` −1001301, `FAMILY_THICK_PARAM` −1001302,
`ROOM_NAME` −1006900, `ROOM_NUMBER` −1006901).

### Vistas y hojas

Toda vista deriva de `DBView` (`m_viewName`, `m_scale` como fraccion: 0,01 = 1:100, `m_origin`, `m_viewDir`,
`m_horzDir`, `m_vertDir`, `m_isTemplate`, `m_viewTemplateId`, `m_dbViewTypeId`, `m_viewerId`, `m_dbDrawingId`); la clase
dice que es (`DBViewPlan`, `DBViewSection` —secciones y alzados—, `DBView3d`, `DBViewSchedule`, `DBViewDrafting`…). Una
**hoja** es una `DBViewDrafting` de categoria `OST_Sheets` (−2003100) con `m_sheetNumber`; sus ventanas son los
`Viewport` (`m_dbViewId`, `m_dbDrawingId`, `m_offset`) que nombra el `DBDrawing` de la hoja (`m_viewports`). El
**recorte** esta en el `Viewer` de la vista: `m_boundedSpace` (`BoundedSpace`: origen, tres ejes, el par alto/bajo de
cada eje y `m_isOn`).

### Materiales

`MaterialElem.m_pMaterial` (`Material`): `m_name`, `m_color` (un `COLORREF`, `0x00BBGGRR`: «Phase-Demo» sale rojo),
`m_transparency` y `m_smoothness` (0-1), `m_shininess`, los patrones de superficie y corte con sus colores,
`m_appearanceAssetId` y `m_asset` (`m_sName`, `m_sLibrary`). Por elemento: los parametros de tipo material y, si no
tiene, las capas de su tipo: `HostObjAttr.m_pCompoundStructure.m_layers` (`CompoundStructureLayer`: `m_materialId`,
`m_layerWidth`, `m_layerFunction`).

### Geometria

El grafico de un elemento es un `GElement` (`GRep`: `m_bBox`, `m_tightbBox`, `m_elementId`, `m_subNodes`), un arbol de
`GNode`. Cada nodo lleva un `GInfo` (`m_categoryId`, `m_tag`, `m_controlCommand`, `m_flags`). Lo que sigue se midio el
10-nov-2026 dibujando los modelos y mirandolos (las cajas, que era lo que se media antes, coincidian con media
geometria mal):

- `GGroup`: mas nodos. **Un grupo con el bit 25 de `GInfo.m_flags` (0x0200_0000) es de referencia**: las caras sueltas
  que Revit guarda junto al solido de un muro o un suelo (su cara de fuera, la de dentro, el eje) para acotar y unir.
  No se ven en Revit; dibujadas se montan sobre las del solido y tapan puertas y ventanas. Medido: en tres proyectos,
  los 36, 319 y 6660 solidos que cuelgan de un grupo asi son todos de una sola cara plana.
- `GFilter`: un grupo con condiciones (`m_oConditions`). Las que se entienden:
  - `GConditionDir` y `GConditionCut` (mirando por un eje `m_dir`, o cortado por el plano de la vista): lo que una
    familia dibuja solo en planta o en alzado. En una vista 3D no se cumplen; con `m_negateDirCondition`, si («todo
    menos en planta» es la forma 3D).
  - `GConditionInt` con `m_param` 3: el nivel de detalle de la vista (`m_value` 1 bajo, 2 medio, 3 fino); `m_comp` 3
    es «igual» y 0 «distinto». Varias seguidas valen con que se cumpla una («bajo o medio»: el eje de una tuberia,
    que en fino es el tubo). Se dibuja lo de fino: sin esto una viga salia dos veces, con su forma media y con la fina.
  - `GConditionInt` con otros `m_param` (6…), `GConditionViewType`, `GConditionVModeType`, `GConditionSelected`,
    `GConditionHemisphere`, `GConditionClip`: no se conocen y no esconden nada.
- `Geometry` (`GBRep`): `m_pFaces` y `m_pEdges`. Su `GInfo.m_categoryId` es el **estilo grafico** del solido (un
  `GStyleElem`: `m_categoryId`, la subcategoria, y `m_pGStyle.m_materialElemId`, su material). El de categoria
  -2001121 (`OST_LightingFixtureSource`) es la forma del haz de una luminaria (una esfera o un cono de metros):
  Revit la esconde y aqui no se dibuja.
- `Face`: su superficie (`m_pSurf`), sus lazos (`m_pFirstLoop`, un `EdgeLoop` encadenado por `m_nextLoop`) y **su
  material** (`m_renderStyleId`, el ElementId de un `MaterialElem`; -1 si no trae: vale el del estilo o el del
  elemento). El vidrio de una ventana y su marco son caras del mismo solido con distinto material.
- Un lazo es circular por `Edge.m_next[lado]`, donde `lado` es la posicion de la cara en `Edge.m_pFace`. En una
  costura (un cilindro entero), las dos caras de la arista son la misma y el lazo la recorre una vez por cada lado.
  **Las aristas no traen curva 3D**: traen sus extremos (`m_firstAndLastEdgePnts`) y, si son curvas, puntos
  interiores (`m_interiorEdgePnts`), cada uno como `EdgePnt.uv[2]`: sus (u, v) en cada una de sus dos caras, en el
  sentido del lado 0 (el lado 1 la recorre al reves).
- **Hacia donde mira una cara** lo dice el sentido en que recorre su contorno (antihorario visto desde fuera), no
  `Surface.m_orientFlag`. Una cara puede tener varios contornos (las cuatro tapas de las patas de una mesa en una
  sola cara): los lazos que giran como el de mayor area son contornos y los que giran al reves, agujeros del
  contorno que los contiene.
- Superficies (cada punto guardado de cada arista, evaluado por sus dos caras, da el mismo punto: 346 000 costuras
  en cinco proyectos de 2016 a 2025, ninguna a mas de 0,001 ft):
  - `Plane`: `m_origin + u·m_xVec + v·m_yVec`.
  - `CylSurf`: `m_center + r·(cos u·m_xVec + sin u·m_yVec) + v·m_zVec`. El `u` de un punto puede venir corrido una
    vuelta respecto del anterior: se desenrolla a lo largo del lazo.
  - `ConeSurf`: `m_center + v·(sen a·(cos u·m_xVec + sin u·m_yVec) + cos a·m_zVec)`, con `a = m_halfAngle`: el
    centro es el vertice y `v` la distancia por la generatriz.
  - `RuledSurf`: `(1-v)·C1(u) + v·C2(u)`; `u` va de 0 a 1 sobre el tramo (`GCurve.m_endParams`) de cada perfil
    (`GLine`: `m_origin + t·m_dirVec`; `GArc`: `m_center + r·(cos t·m_xVec + sin t·m_yVec)`); un perfil nulo es un
    punto (`m_Point1`/`m_Point2`).
  - `SurfRev`: el perfil (`m_pProfileCurve`), dado en el marco (`m_xVec`, `m_yVec`, `m_zVec`) de la superficie,
    girado `u` alrededor de su eje z desde `m_center`; `v` es el parametro del perfil.
  - `OffsetSurf`: su base y `m_distance` por la normal.
  - `HermiteSurf`, y las regladas o de revolucion con un perfil que no es recta ni arco (splines, elipses): no se
    evaluan; sus caras se arman, planas, con los puntos de las caras vecinas.
- `GInstance`: un ejemplar. `m_instanceInfo.m_Trf` es `m_3x3` **por filas** y `m_or`: `p' = M·p + o` (con la traspuesta
  solo 8624 de los 11 591 montantes y paneles de Core Interior caen en su caja; con esta, todos); `m_symbolId` es el tipo
  cuyo `GElement` (en coordenadas de familia) se dibuja. Si la matriz es un espejo, los triangulos se dan la vuelta.
  Algunos traen ademas `m_oEmbeddedSymbolGRep`.
- `m_tightbBox` no es «la caja de lo que se ve»: en una luminaria deja fuera sus propios focos. No se usa.
- `GPolyMesh` (`m_pFacetedTopology`): mallas guardadas; se leen desde el 13-nov-2026 (ver «Dibujos 2D»).

Teselado (`geometria`): cada arista se resuelve una vez, con los puntos de una de sus dos caras (la curva, si hay), y
las dos caras usan esos mismos puntos; los vertices iguales se comparten, asi que un solido cerrado da una malla
cerrada. Cada cara se triangula en su (u, v) (orejas con puentes a los agujeros); en un cilindro los triangulos largos
se cambian por una cremallera (si no, cortan por dentro: las patas de una mesa salian retorcidas) y en las de doble
curvatura se agregan puntos por dentro. Las curvas se parten cada 22,5°, 15° o 5° segun el detalle, y los arcos chicos
de las de doble curvatura, por su flecha (3, 1 y 0,3 mm). Despues se cierran las juntas en T del propio B-rep y cada
pieza cerrada se orienta por su volumen.

Lo que no es obra (`ifc::exportable`): el modelo analitico (`AnalyticalPanel`, `AnalyticalMember`,
`BoundaryConditions`), las masas (`OST_Mass`, `FormElem`, `MassLevelData`), las piezas (`DPart`, que repiten su
elemento), los huecos (`…Opening`), las rejillas de croquis y de guia y las cajas de seccion (`ModelClipBox`).

### IFC

`ifc` escribe IFC4 (ReferenceView): estructura espacial con una planta por nivel de edificio, productos con la clase IFC
de su categoria, `Name` «Familia:Tipo:Id», `ObjectType`, `Tag` = ElementId, la geometria de cada tipo una vez
(`IfcRepresentationMap` + `IfcMappedItem`), un `IfcTriangulatedFaceSet` por material con su `IfcStyledItem`, un
`IfcPropertySet` «Revit», materiales con color; de una familia, sus formas. Releido con el mismo
comparador da las mismas cajas que la geometria.

## Lo que no se sabe (o no se hizo)

- Las armaduras (`Rebar`: 14 en la muestra de estructuras, sin categoria en la tabla): con lo que se lee hoy su grafico
  no da ninguna cara y no se dibujan; no se ha mirado como guardan la barra. Tampoco se dibujan el modelo analitico (se
  deja fuera a proposito) ni los `JoistSystem` (sus viguetas si: son ejemplares sueltos). En esa muestra salen sin geometria
  37 `GM_OpeningWall` y 20 `SC_Reference Column` (por su nombre, familias que solo abren un hueco o marcan un eje).
- Las imagenes incrustadas (`ImageHolder.m_pRasterImage.m_compressedImage`: un JPEG o PNG tal cual) se leen como un
  bloque de bytes (`Valor::Bytes`) y no se usan.
- El almacenamiento extensible (las entidades ES se nombran por GUID con un esquema propio del documento).
- `HermiteSurf` y las NURBS, las condiciones de los
  `GFilter` que no son de direccion, corte o nivel de detalle, los cortes de las uniones (Revit recorta los pilares
  con los muros en su exportacion; aqui salen enteros).
- Los nombres de casi todos los `BuiltInParameter` y de las categorias que no estan en la tabla.
- El subproyecto de cada elemento: el corpus no tiene archivos de trabajo compartido.
- `Global/Latest` (el documento: una lista de objetos raiz, sin decodificar) y la suma de los cuerpos.
- Los archivos anteriores a 2016: una familia de 2013 (la unica muestra) tiene el esquema sin la lista de GUID de
  cada clase y sin `ElementHeader`: sus registros se guardan de otra forma. Se lee su nivel 1 y el modelo da
  `Error::VersionNoSoportada`.

## Corpus

Bajado solo al scratch, nunca al repo (40 archivos):

- Los proyectos de muestra de Autodesk (`rac_basic` de 2016 a 2027 y `rst_basic` de 2016, 2020, 2023 y 2025), de su
  servidor de descargas (`revit.downloads.autodesk.com/download/<año>RVT_RTM/Docs/InProd/…`; la lista con sus hashes
  está en `research/autodesk-sample-projects.tsv` de rvt-rs). Sin exportación de Revit.
- Los cuatro modelos RE1 de <https://github.com/Drshelden/IFC-ECS> (MIT, Revit 2025) con sus exportaciones IFC2X3 de
  Revit, y la exportación IFC4 de Core Interior de magnetar (`IFC Exports/2024_Core_Interior_slim.ifc`): los oráculos
  de categorías, niveles, tipos y geometría.
- La casa `AA-SingleDwellingHouse` (Revit 2026) de flowbim.ee (sin su IFC: la dirección dio 404).

- Las 12 familias de muestra de Autodesk `rac_basic_sample_family` de 2016 a 2027 (las reúne
  <https://github.com/phi-ag/rvt>, Unlicense; los archivos son de Autodesk).
- De <https://github.com/magnetar-io/revit-test-datasets> (MIT): los proyectos `2024_Core_Interior.rvt` (34 MB,
  Revit 2024) y `Revit_IFC5_Einhoven.rvt` (Revit 2023) y 4 familias de Revit 2020.

El proyecto de muestra de Autodesk (`rac_basic_sample_project.rvt`) no se pudo bajar: su página de descargas
redirige a un 503.

## Datos del proyecto, cajetín, revisiones y ejes (12-nov-2026)

Medido en las muestras de Autodesk de Revit 2024 (Snowdon Towers, `rac*`, `rst*`, `rme*`, DACH), leyendo los
registros con el esquema del propio archivo (`lrvt-dump elemento <archivo> <id>`); los nombres de los campos son los
del esquema, y los ids de los parámetros integrados se comprobaron por sus valores en esas muestras.

- **Datos del proyecto**: el elemento de clase `ProjectInfo` (categoría -2003101) lleva en sus parámetros de texto
  `PROJECT_NUMBER` (-1006316), `PROJECT_NAME` (-1006317), `PROJECT_ADDRESS` (-1006318), `CLIENT_NAME` (-1006319),
  `PROJECT_STATUS` (-1006320), `PROJECT_ISSUE_DATE` (-1006321), `PROJECT_AUTHOR` (-1019005),
  `PROJECT_BUILDING_NAME` (-1019006), `PROJECT_ORGANIZATION_DESCRIPTION` (-1019007) y
  `PROJECT_ORGANIZATION_NAME` (-1019008), más los parámetros de proyecto de cada oficina (ids positivos). Las fechas
  son texto libre («6/1/2023», «04-03-2018», o el «Issue Date» de la plantilla sin rellenar).
- **Cajetín de una hoja**: la `DBViewDrafting` que es la hoja (`m_sheetNumber`) trae `m_drawnBy`, `m_checkedBy`,
  `m_designedBy`, `m_approvedBy`, `m_issueDate`, `m_date` y `m_explicitlyPresentRevisionIds` (ids de
  `ProjectRevision`). Ver `vistas::Cajetin`.
- **Revisiones**: cada `ProjectRevision` trae `m_sequenceNumber`, `m_date`, `m_description`, `m_issuedBy`,
  `m_issuedTo` y `m_numberStr`. Ver `modelo::Revision`.
- **Nivel y corte de una planta**: una `DBViewPlan` guarda su nivel en `m_genElemId` (no en `m_assocLevelId`) y en
  `m_cutPlaneElev` la cota **absoluta** del plano de corte en pies (nivel + altura de corte); las de techo y las de
  emplazamiento traen centinelas (±1e9, o 328 pies).
- **Ejes** (`Grid`): `m_text` es el nombre y `m_pSurface` un `Plane` vertical: `m_origin`, dos direcciones (`m_xVec`,
  `m_yVec`: una horizontal, la del eje, y la otra vertical; cuál es cuál cambia de un archivo a otro) y
  `m_Envelope.m_corners` con el tramo en cada dirección. Un eje en arco trae un `CylSurf` de eje vertical (`m_center`,
  `m_xVec`, `m_yVec`, `m_zVec`, `m_radius`) y en `m_Envelope.m_corners` el tramo de `u` (el ángulo) y de `v`: sus
  extremos y su punto de en medio salen de `u0`, `(u0+u1)/2` y `u1` (el `.25` de rst_advanced, el único del corpus). Ver
  `modelo::Eje`.
- **Masas conceptuales**: las formas de una masa en sitio son `ExtrusionElem` (y otras) de categoría
  `OST_MassForm` (-2003404); toda la banda -2003400…-2003423 es de masas y no se dibuja en un proyecto.
- **Lo que no se leía aún** (las anotaciones de cada vista, los cajetines como dibujo, las tablas, la topografía
  antigua, la vegetación y el entorno) se lee desde el 13-nov-2026: ver las secciones que siguen.

## Dibujos 2D, anotaciones, láminas y tablas (13-nov-2026)

Medido en las mismas muestras de Revit 2024, con `lrvt-dump elemento`, `lrvt-dump clase` y `lrvt-dump nodos2d`
(qué nodos cuelgan del gráfico de cada clase y categoría). Nada viene de código ajeno: todo son los nombres del
esquema del propio archivo y lo que se ve al dibujarlo.

### Lo que un gráfico dibuja en 2D (`dibujos`)

- Del `GElement` cuelgan, además de sólidos, **curvas**: `GLine` (`m_origin + t·m_dirVec`, con `m_endParams`; sin
  tramo es un eje y no se dibuja), `GArc` (`m_center`, `m_xVec`, `m_yVec`, `m_radius`; con `m_endParams` iguales es
  un círculo entero), `GEllipse` (`m_xLen`, `m_yLen`), `GHermiteSpline` (`m_NodeArray` de `SplineNode`: parámetro,
  punto y tangente; cada tramo es un Hermite cúbico), `GNurbSpline` (se da la quebrada de sus puntos de control) y
  `GPolyLine` (`m_coord`); y **textos**, `GRichText`: `m_arrRtfRawData` (RTF), `m_modelOrigin` (la esquina de arriba
  a la izquierda de su caja), `m_modelXUnitVec`/`m_modelYUnitVec`, `m_defaultFontSize` (pies de papel),
  `m_layoutWidthHimetric` (el ancho de la caja, en centésimas de milímetro) y `m_defaultHorizontalTextAlignment`
  (0 izquierda, 1 derecha, 2 centro).
- El símbolo de una etiqueta, de un cajetín, de una anotación genérica o de un componente de detalle es un
  `FamilySymbol` con esas curvas **en pies de papel** (un cajetín A1: 2,76 × 1,95). Una línea de detalle o de modelo
  (`CurveElem`) trae su curva en pies del modelo; una región rellena (`FilledRegion`), una cara plana.
- **Lo que una familia dibuja solo en planta o en alzado** (el abatimiento de una puerta, la silueta de un árbol)
  cuelga de un `GFilter` con un `GConditionDir` (`m_dir`; `m_comp` 0 u 8 en el filtro de fuera, 10 en los de dentro,
  que no esconden nada más). En 3D no se ve; aquí se guarda con su eje (`Curva::solo_por`) y quien dibuja una vista
  lo pone si mira por él.
- **`GPolyMesh`** (antes sin leer): `m_pFacetedTopology` (`FacetedTopology0`) trae `m_pointsArr` (los puntos, `f32`)
  y `m_facetsArr` (los índices de cada cara). Son las **superficies topográficas clásicas** (`SiteSurface`,
  `OST_Topography`) y las siluetas con que Revit guarda los árboles, las personas y los coches RPC
  (`OST_Planting`, `OST_Entourage`): desde ahora salen en 3D. `m_materialID` es su material.

### Anotaciones (`anotaciones`)

El gráfico de una anotación es un `SerializedDummy` (Revit la vuelve a dibujar): todo sale de su cuerpo. La vista a
la que pertenece es `m_ownerViewId` de su cabecera.

- **`TextNote`**: `m_oSavedRtfData.m_arrRtfStream` (RTF), `m_orig`, `m_baseVec`, `m_upVec`, `m_lineWidth` (el ancho
  de su caja, en pies de papel: el texto se parte ahí), `m_attrId` (su tipo, `TextNoteAttributes`) y `m_leaders`
  (`Leader`: `m_end`, `m_elbow`, `m_anchor`). **El alto de letra no está en el tipo sino en su `FontElem`**
  (`m_ownerId` = el tipo; `m_pFont.m_size`, en pies de papel: 0,01148 = 3,5 mm). El parámetro -1006326 del tipo es
  el tabulador (12,7 mm), no el alto.
- **`m_flags` de un texto**: los dos bits bajos son la alineación horizontal (0 izquierda, 1 centro, 2 derecha; los
  bits 6-8 dicen lo mismo de a uno) y 0x200 / 0x400 / 0x800, arriba, al medio y abajo. `m_orig` es el punto de esa
  alineación (el centro de arriba de un texto centrado).
- **Cotas** (base `Dimension`): `m_refPnts` (los puntos acotados), `m_ArrSegInfo` (`DimSegInfo`: `m_origin`, donde
  va el número; `m_values[0].m_value`, la medida en pies), `m_planeNormal`, `m_styleSymbolId` (`DimensionStyle`,
  con su `FontElem` y su `m_oLinFormatOptions`). `LinearDimString`: `m_pDimLine` (un `GLine`: un punto y la
  dirección de la línea de cota). `RadialDim`: `m_center` y el punto del arco en `m_refPnts[0]`. `AngularDim`:
  `m_pDimArc` (centro y radio) y la medida en radianes. `SpotElevation`: el punto, su cota (`m_values[0]`; los otros
  dos son x e y), `m_bendOrPosPtOffset` (del punto al quiebro) y `m_horizLeaderLength`. Las cotas sin vista dueña son
  de un croquis y no se dibujan.
- **Unidades**: `UnitsElem.m_units.m_formatOptionsMap` (por especie de Forge: `…:length-2.0.0` → `FormatOptions` con
  `m_unitTypeId` —`millimeters`, `feetFractionalInches`…— y `m_accuracy`, el redondeo). Un `FormatOptions` con
  `m_bUseDefault` remite al del proyecto.
- **Etiquetas**: `IndependentTag` (`m_symbolId`, `m_oTagOrientationCell.m_headLocation` y `m_rotationAngle`,
  `m_taggedEntitiesCell.m_taggedEntities[].m_taggedId.m_linkInstOrHostId`) y `RoomTag` (`m_taggedRoomElemId`).
  Su dibujo es el del símbolo, a 1/escala de la vista, en `m_headLocation`.
- **El rótulo de un símbolo** (`FamilySymbol.m_tagNoteData`, `TagNoteData`): `m_orig`, `m_baseVec`, `m_attrId`,
  `m_flags` y `m_paramDataFormattingArr`: cada parámetro que escribe (`m_paramId`, `m_prefix`, `m_suffix`,
  `m_sampleText`). Con el texto de muestra se comprobaron: de la hoja, -1007400 nombre, -1007401 número, -1007402
  escala, -1007403 fecha de emisión, -1007404 dibujó, -1007405 comprobó; del título de una ventana, -1005203 nombre
  de la vista, -1005204 escala, -1005201 número de detalle; de la cabeza de una sección o de un alzado, -1006602
  número de detalle y -1006601 número de lámina; de un nivel o un eje, -1008000 nombre y -1007102 cota; de una
  habitación, -1006902 área (no se guarda: se mide el suelo de su sólido); -1001203 la marca (`ALL_MODEL_MARK`),
  que en una puerta no va en sus parámetros sino en `m_oFamInstSpec` (`FamInstDoor.m_doorNumber`).
- **Ejemplares 2D** (un cajetín, un componente de detalle, una anotación genérica, un norte): `FamilyInstance` con
  vista dueña; `m_pInstanceInfo.m_Trf` coloca el símbolo (en una anotación la matriz ya lleva 1/escala).
- **Marcas de sección**: `Section` (`m_dbViewId`, la vista que genera; `m_frontCut`, los dos extremos del corte).
  La vista que genera una flecha de alzado tiene por visor un `InteriorElevArrow`: así se distingue un alzado de
  una sección (las dos son `DBViewSection`).

### Vistas, láminas y ventanas

- `DBView.m_oHiddenElementsViewSettings.m_hiddenElements` (lo escondido a mano), `DBViewPlan.m_planViewType` (1 de
  suelo, 2 de techo), `m_bottomClipElev`/`m_topClipElev`.
- En una sección, `m_viewDir` apunta **hacia quien mira**: el plano de corte pasa por `m_origin` y se ve hacia
  `-m_viewDir`, hasta el tercer eje del recorte (`BoundedSpace.m_boundOffset[2]`, si `m_boundActive[2]` corta).
- **Una vista en una lámina** (`Viewport`): un punto de la vista, medido desde su origen sobre sus ejes
  (`m_horzDir`, `m_vertDir`), cae en la hoja en `m_offset + m_scale · (u, v)`. `m_labelOrigin` es donde va su título.
- **Tabla en una lámina**: `ScheduleInstance` (`m_scheduleId`, `origin_XYZ`: su esquina de arriba a la izquierda).

### Tablas (`tablas`)

`DBViewSchedule`: `m_pSchema` (`ScheduleSchema`: `m_categoryId`; `m_pFields`, con `m_columnHeading`,
`m_paramElemId`, `m_hidden` y `m_sourceType` —2 es el recuento—; sus ids en `m_fieldIds`, en el mismo orden;
`m_sortFieldArr`; `m_filterArr`; `m_bInstanceSchedule`) y `m_pData` (`ScheduleData.m_SectionData`: la cabecera y el
cuerpo, con sus `TableCellData`). **Las celdas de parámetro van vacías** (`m_cellType` 2): Revit las rellena al
abrir; solo traen texto los encabezados y lo calculado (el recuento, `m_cellType` 6). El número de filas guardado
sirve de comprobación: en la tabla de plantación de `rac_basic` salen las mismas 7 filas con sus recuentos.

### Lo que sigue sin leerse

- Los **filtros** de una tabla (`ScheduleFilter`: `m_fieldId`, `m_filterType`, `m_value`): una tabla con filtros se
  rellena sin ellos y se marca como aproximada. Tampoco las fórmulas ni los campos calculados.
- Las **tramas** de una región (`GFilling`, `FillPatternPlacer`): se da su contorno y su relleno liso.
- Las **flechas de las etiquetas**
  (`TaggedElem.m_elbowOffset`/`m_endOffset`), las **nubes de revisión** como tales (salen sus arcos), las **imágenes**
  de una vista (`ImageInstance`, `GImage`: el logotipo de un cajetín), las leyendas de colores y las **miniaturas
  por vista** (no se ha encontrado ninguna guardada: solo `RevitPreview4.0`, la del archivo).
- La vegetación y el entorno que no traen ni silueta: `pixpin-cad-android` les pone un suplente de su tamaño.
