# Anexo A. Identificadores de campo y ubicaciones por defecto

Tablas numéricas generadas por guion (no escritas a mano). Complementan el documento 03.

Cómo leerlas:

- **ID**: los 16 bits bajos del identificador de campo. El identificador completo de 32 bits suma el prefijo de la entidad:
  `0x0B40` tarea, `0x0C40` recurso, `0x0F40` asignación (por ejemplo, el nombre de la tarea es `0x0B40000E`). Coincide con
  las constantes `pjTask…`, `pjResource…`, `pjAssignment…` del modelo de objetos de Project.
- **Campo**: el nombre del campo en Project (en inglés).
- **Tipo**: el tipo de almacenamiento, definido en el documento 03 (§ «Tipos de almacenamiento»).
- **Unid.**: para las duraciones, el ID del campo que guarda su unidad.
- **MPP9 / MPP12 / MPP14**: ubicación **por defecto**, la que se usa solo cuando el archivo no trae mapa de campos.
  `F0+24` = bloque fijo 0 (FixedData), desplazamiento 24; `F1+…` = bloque fijo 1 (Fixed2Data); `V86` = dato variable con
  clave 86; `meta` = bits en el bloque meta (ver documento 04); `—` = sin ubicación por defecto.
  La marca `✓` dice que esa misma ubicación se observó en el mapa de campos de al menos un archivo de muestra de esa
  versión; `✗`, que los mapas observados la ponen en otro sitio (el mapa del archivo manda siempre); sin marca, que el
  campo no aparece en los mapas observados o no se pudo comparar.

La ubicación por defecto de MPP14 corresponde a la disposición de Project 2010; Project 2013 y posteriores reordenan
los bloques fijos (por eso varias filas de MPP14 llevan `✓` solo gracias a los archivos de 2010) y siempre traen mapa.


## Tareas (prefijo `0x0B40`)

| ID | Campo | Tipo | Unid. | MPP9 | MPP12 | MPP14 |
|---:|---|---|---:|---|---|---|
| 0 | Work | trabajo |  | F0+168 ✓ | F0+168 ✓ | F0+126 ✓ |
| 1 | Baseline Work | trabajo |  | F0+176 ✓ | F0+176 ✓ | V1 ✓ |
| 2 | Actual Work | trabajo |  | F0+184 ✓ | F0+184 ✓ | F0+134 ✓ |
| 3 | Work Variance | duración |  | — | — | — |
| 4 | Remaining Work | trabajo |  | F0+192 ✓ | F0+192 ✓ | F0+142 ✓ |
| 5 | Cost | moneda |  | F0+200 ✓ | F0+200 ✓ | F0+150 ✓ |
| 6 | Baseline Cost | moneda |  | F0+232 ✓ | F0+232 ✓ | V6 ✓ |
| 7 | Actual Cost | moneda |  | F0+216 ✓ | F0+216 ✓ | F0+166 ✓ |
| 8 | Fixed Cost | moneda |  | F0+208 ✓ | F0+208 ✓ | F0+158 ✓ |
| 9 | Cost Variance | moneda |  | — | — | — |
| 10 | Remaining Cost | moneda |  | F0+224 ✓ | F0+224 ✓ | F0+174 ✓ |
| 11 | BCWP | moneda |  | — | — | — |
| 12 | BCWS | moneda |  | — | — | — |
| 13 | SV | moneda |  | — | — | — |
| 14 | Name | texto |  | V11 ✓ | V14 ✓ | V14 ✓ |
| 15 | Notes | notas |  | V144 ✓ | V15 ✓ | V15 ✓ |
| 16 | WBS | texto |  | V10 ✓ | V16 ✓ | V16 ✓ |
| 17 | Constraint Type | restricción |  | F0+80 ✓ | F0+80 ✓ | F0+56 ✓ |
| 18 | Constraint Date | fecha-hora |  | F0+112 ✓ | F0+112 ✓ | F0+80 ✓ |
| 19 | Critical | booleano |  | — | — | — |
| 20 | Leveling Delay | duración | 178 | F0+82 ✓ | F0+82 ✓ | F0+58 ✓ |
| 21 | Free Slack | duración | 181 | F0+24 ✓ | F0+24 ✓ | F0+24 ✓ |
| 22 | Total Slack | duración |  | — | — | — |
| 23 | ID | entero32 |  | F0+4 ✓ | F0+4 ✓ | F0+4 ✓ |
| 24 | Milestone | booleano |  | — | — | — |
| 25 | Priority | prioridad |  | F0+120 ✓ | F0+120 ✓ | F0+88 ✓ |
| 26 | Subproject File | texto |  | V160 ✓ | V26 ✓ | V26 ✓ |
| 27 | Baseline Duration | duración | 179 | F0+74 ✓ | F0+74 ✓ | V1301 ✗ |
| 28 | Actual Duration | duración | 181 | F0+66 ✓ | F0+66 ✓ | F0+48 ✓ |
| 29 | Duration | duración | 181 | F0+60 ✓ | F0+60 ✓ | — |
| 30 | Duration Variance | duración |  | — | — | — |
| 31 | Remaining Duration | duración | 181 | F0+70 ✓ | F0+70 ✓ | F0+52 ✓ |
| 32 | Percent Complete | porcentaje |  | F0+122 ✓ | F0+122 ✓ | F0+90 ✓ |
| 33 | Percent Work Complete | porcentaje |  | F0+124 ✓ | F0+124 ✓ | F0+92 ✓ |
| 34 | Fixed Duration | booleano |  | — | — | — |
| 35 | Start | fecha-hora |  | F0+88 ✓ | F0+88 ✓ | F1+50 ✗ |
| 36 | Finish | fecha-hora |  | F0+92 ✓ | F0+92 ✓ | F1+54 ✗ |
| 37 | Early Start | fecha-hora |  | F0+148 ✓ | F0+148 ✓ | F0+106 ✓ |
| 38 | Early Finish | fecha-hora |  | F0+8 ✓ | F0+8 ✓ | F0+8 ✓ |
| 39 | Late Start | fecha-hora |  | F0+12 ✓ | F0+12 ✓ | F0+12 ✓ |
| 40 | Late Finish | fecha-hora |  | F0+152 ✓ | F0+152 ✓ | F0+110 ✓ |
| 41 | Actual Start | fecha-hora |  | F0+96 ✓ | F0+96 ✓ | F0+72 ✓ |
| 42 | Actual Finish | fecha-hora |  | F0+100 ✓ | F0+100 ✓ | F0+76 ✓ |
| 43 | Baseline Start | fecha-hora |  | F0+104 ✓ | F0+104 ✓ | V1299 ✗ |
| 44 | Baseline Finish | fecha-hora |  | F0+108 ✓ | F0+108 ✓ | V1300 ✗ |
| 45 | Start Variance | duración |  | — | — | — |
| 46 | Finish Variance | duración |  | — | — | — |
| 47 | Predecessors | lista-vínculos |  | — | — | — |
| 48 | Successors | lista-vínculos |  | — | — | — |
| 49 | Resource Names | texto |  | — | — | — |
| 50 | Resource Initials | texto |  | — | — | — |
| 51 | Text1 | texto |  | V14 ✓ | V51 ✓ | V51 ✓ |
| 52 | Start1 | fecha-hora |  | V24 ✓ | V52 ✓ | V52 ✓ |
| 53 | Finish1 | fecha-hora |  | V25 ✓ | V53 ✓ | V53 ✓ |
| 54 | Text2 | texto |  | V15 ✓ | V54 ✓ | V54 ✓ |
| 55 | Start2 | fecha-hora |  | V26 ✓ | V55 ✓ | V55 ✓ |
| 56 | Finish2 | fecha-hora |  | V27 ✓ | V56 ✓ | V56 ✓ |
| 57 | Text3 | texto |  | V16 ✓ | V57 ✓ | V57 ✓ |
| 58 | Start3 | fecha-hora |  | V28 ✓ | V58 ✓ | V58 ✓ |
| 59 | Finish3 | fecha-hora |  | V29 ✓ | V59 ✓ | V59 ✓ |
| 60 | Text4 | texto |  | V17 ✓ | V60 ✓ | V60 ✓ |
| 61 | Start4 | fecha-hora |  | V30 ✓ | V61 ✓ | V61 ✓ |
| 62 | Finish4 | fecha-hora |  | V31 ✓ | V62 ✓ | V62 ✓ |
| 63 | Text5 | texto |  | V18 ✓ | V63 ✓ | V63 ✓ |
| 64 | Start5 | fecha-hora |  | V32 ✓ | V64 ✓ | V64 ✓ |
| 65 | Finish5 | fecha-hora |  | V33 ✓ | V65 ✓ | V65 ✓ |
| 66 | Text6 | texto |  | V19 ✓ | V66 ✓ | V66 ✓ |
| 67 | Text7 | texto |  | V20 ✓ | V67 ✓ | V67 ✓ |
| 68 | Text8 | texto |  | V21 ✓ | V68 ✓ | V68 ✓ |
| 69 | Text9 | texto |  | V22 ✓ | V69 ✓ | V69 ✓ |
| 70 | Text10 | texto |  | V23 ✓ | V70 ✓ | V70 ✓ |
| 71 | Marked | booleano |  | — | — | — |
| 72 | Flag1 | booleano |  | — | — | — |
| 73 | Flag2 | booleano |  | — | — | — |
| 74 | Flag3 | booleano |  | — | — | — |
| 75 | Flag4 | booleano |  | — | — | — |
| 76 | Flag5 | booleano |  | — | — | — |
| 77 | Flag6 | booleano |  | — | — | — |
| 78 | Flag7 | booleano |  | — | — | — |
| 79 | Flag8 | booleano |  | — | — | — |
| 80 | Flag9 | booleano |  | — | — | — |
| 81 | Flag10 | booleano |  | — | — | — |
| 82 | Rollup | booleano |  | — | — | — |
| 83 | CV | moneda |  | — | — | — |
| 84 | Project | texto |  | — | — | — |
| 85 | Outline Level | entero16 |  | F0+40 | F0+40 | F0+40 |
| 86 | Unique ID | entero32 |  | F0+0 ✓ | F0+0 ✓ | F0+0 ✓ |
| 87 | Number1 | número |  | V45 ✓ | V87 ✓ | V87 ✓ |
| 88 | Number2 | número |  | V46 ✓ | V88 ✓ | V88 ✓ |
| 89 | Number3 | número |  | V47 ✓ | V89 ✓ | V89 ✓ |
| 90 | Number4 | número |  | V48 ✓ | V90 ✓ | V90 ✓ |
| 91 | Number5 | número |  | V49 ✓ | V91 ✓ | V91 ✓ |
| 92 | Summary | booleano |  | — | — | — |
| 93 | Created | fecha-hora |  | F0+130 ✓ | F0+130 ✓ | F0+98 ✓ |
| 94 | Notes | notas |  | V144 | V15 | V15 |
| 95 | Unique ID Predecessors | texto |  | — | — | — |
| 96 | Unique ID Successors | texto |  | — | — | — |
| 97 | Objects | número |  | — | — | — |
| 98 | Linked Fields | booleano |  | — | — | — |
| 99 | Resume | fecha-hora |  | F0+20 ✓ | F0+20 ✓ | F0+20 ✓ |
| 100 | Stop | fecha-hora |  | F0+16 ✓ | F0+16 ✓ | F0+16 ✓ |
| 101 | Resume No Earlier Than | fecha-hora |  | F0+116 ✓ | F0+116 ✓ | F0+84 ✓ |
| 102 | Outline Number | texto |  | — | — | — |
| 103 | Duration1 | duración | 183 | V55 ✓ | V103 ✓ | V103 ✓ |
| 104 | Duration2 | duración | 184 | V57 ✓ | V104 ✓ | V104 ✓ |
| 105 | Duration3 | duración | 185 | V59 ✓ | V105 ✓ | V105 ✓ |
| 106 | Cost1 | moneda |  | V134 ✓ | V106 ✓ | V106 ✓ |
| 107 | Cost2 | moneda |  | V135 ✓ | V107 ✓ | V107 ✓ |
| 108 | Cost3 | moneda |  | V136 ✓ | V108 ✓ | V108 ✓ |
| 109 | Hide Bar | booleano |  | — | — | — |
| 110 | Confirmed | booleano |  | — | — | — |
| 111 | Update Needed | booleano |  | — | — | — |
| 112 | Contact | texto |  | V12 ✓ | V112 ✓ | V112 ✓ |
| 113 | Resource Group | texto |  | — | — | — |
| 119 | Complete Through | fecha-hora |  | — | — | — |
| 120 | ACWP | moneda |  | — | — | — |
| 128 | Type | tipo-tarea |  | F0+126 ✓ | F0+126 ✓ | F0+94 ✓ |
| 129 | Recurring | booleano |  | F0+134 ✗ | F0+134 ✗ | — |
| 132 | Effort Driven | booleano |  | — | — | — |
| 152 | Duration Units | unidad-tiempo |  | F0+58 ✓ | F0+58 ✓ | — |
| 160 | Parent Task Unique ID | entero32 |  | F0+36 ✓ | F0+36 ✓ | F0+36 ✓ |
| 163 | Overtime Work | duración |  | — | — | — |
| 164 | Actual Overtime Work | trabajo |  | V3 ✓ | V164 ✓ | V164 ✓ |
| 165 | Remaining Overtime Work | trabajo |  | V4 ✓ | V165 ✓ | V165 ✓ |
| 166 | Regular Work | duración |  | — | — | — |
| 168 | Overtime Cost | moneda |  | V5 ✓ | V168 ✓ | V168 ✓ |
| 169 | Actual Overtime Cost | moneda |  | V6 ✓ | V169 ✓ | V169 ✓ |
| 170 | Remaining Overtime Cost | moneda |  | V7 ✓ | V170 ✓ | V170 ✓ |
| 178 | Leveling Delay Units | unidad-tiempo |  | F0+86 ✓ | F0+86 ✓ | F0+62 ✓ |
| 179 | Baseline Duration Units | unidad-tiempo |  | F0+78 ✓ | F0+78 ✓ | V179 ✓ |
| 181 | Actual Duration Units | unidad-tiempo |  | F0+64 ✓ | F0+64 ✓ | F0+46 ✓ |
| 183 | Duration1 Units | unidad-tiempo |  | V56 ✓ | V183 ✓ | V183 ✓ |
| 184 | Duration2 Units | unidad-tiempo |  | V58 ✓ | V184 ✓ | V184 ✓ |
| 185 | Duration3 Units | unidad-tiempo |  | V60 ✓ | V185 ✓ | V185 ✓ |
| 200 | Fixed Cost Accrual | acumulación |  | F0+128 ✓ | F0+128 ✓ | F0+96 ✓ |
| 202 | Recurring | booleano |  | F0+134 ✓ | F0+134 ✓ | — |
| 203 | Recurring Data | binario |  | V76 ✓ | V203 ✓ | V203 ✓ |
| 205 | Indicators | texto |  | — | — | — |
| 215 | Hyperlink Data | binario |  | V133 ✓ | V215 ✓ | V215 ✓ |
| 217 | Hyperlink | texto |  | — | — | — |
| 218 | Hyperlink Address | texto |  | — | — | — |
| 219 | Hyperlink Subaddress | texto |  | — | — | — |
| 220 | Hyperlink Href | texto |  | — | — | — |
| 224 | Assignment | booleano |  | — | — | — |
| 225 | Overallocated | booleano |  | — | — | — |
| 232 | External Task | booleano |  | — | — | — |
| 242 | Subproject Task Unique ID | entero32 |  | V9 ✓ | V242 ✓ | V242 ✓ |
| 246 | Subproject Read Only | booleano |  | — | — | — |
| 249 | Outline Level | entero16 |  | F0+40 ✓ | F0+40 ✓ | F0+40 ✓ |
| 250 | Response Pending | booleano |  | — | — | — |
| 251 | Teamstatus Pending | booleano |  | — | — | — |
| 252 | Leveling Can Split | booleano |  | — | — | — |
| 253 | Level Assignments | booleano |  | — | — | — |
| 255 | Subproject Task ID | entero32 |  | V79 ✓ | V255 ✓ | V255 ✓ |
| 256 | Work Contour | perfil-trabajo |  | — | — | — |
| 258 | Cost4 | moneda |  | V137 ✓ | V258 ✓ | V258 ✓ |
| 259 | Cost5 | moneda |  | V138 ✓ | V259 ✓ | V259 ✓ |
| 260 | Cost6 | moneda |  | V139 ✓ | V260 ✓ | V260 ✓ |
| 261 | Cost7 | moneda |  | V140 ✓ | V261 ✓ | V261 ✓ |
| 262 | Cost8 | moneda |  | V141 ✓ | V262 ✓ | V262 ✓ |
| 263 | Cost9 | moneda |  | V142 ✓ | V263 ✓ | V263 ✓ |
| 264 | Cost10 | moneda |  | V143 ✓ | V264 ✓ | V264 ✓ |
| 265 | Date1 | fecha-hora |  | V80 ✓ | V265 ✓ | V265 ✓ |
| 266 | Date2 | fecha-hora |  | V81 ✓ | V266 ✓ | V266 ✓ |
| 267 | Date3 | fecha-hora |  | V82 ✓ | V267 ✓ | V267 ✓ |
| 268 | Date4 | fecha-hora |  | V83 ✓ | V268 ✓ | V268 ✓ |
| 269 | Date5 | fecha-hora |  | V84 ✓ | V269 ✓ | V269 ✓ |
| 270 | Date6 | fecha-hora |  | V85 ✓ | V270 ✓ | V270 ✓ |
| 271 | Date7 | fecha-hora |  | V86 ✓ | V271 ✓ | V271 ✓ |
| 272 | Date8 | fecha-hora |  | V87 ✓ | V272 ✓ | V272 ✓ |
| 273 | Date9 | fecha-hora |  | V88 ✓ | V273 ✓ | V273 ✓ |
| 274 | Date10 | fecha-hora |  | V89 ✓ | V274 ✓ | V274 ✓ |
| 275 | Duration4 | duración | 337 | V61 ✓ | V275 ✓ | V275 ✓ |
| 276 | Duration5 | duración | 338 | V63 ✓ | V276 ✓ | V276 ✓ |
| 277 | Duration6 | duración | 339 | V65 ✓ | V277 ✓ | V277 ✓ |
| 278 | Duration7 | duración | 340 | V67 ✓ | V278 ✓ | V278 ✓ |
| 279 | Duration8 | duración | 341 | V69 ✓ | V279 ✓ | V279 ✓ |
| 280 | Duration9 | duración | 342 | V71 ✓ | V280 ✓ | V280 ✓ |
| 281 | Duration10 | duración | 343 | V73 ✓ | V281 ✓ | V281 ✓ |
| 282 | Start6 | fecha-hora |  | V34 ✓ | V282 ✓ | V282 ✓ |
| 283 | Finish6 | fecha-hora |  | V35 ✓ | V283 ✓ | V283 ✓ |
| 284 | Start7 | fecha-hora |  | V36 ✓ | V284 ✓ | V284 ✓ |
| 285 | Finish7 | fecha-hora |  | V37 ✓ | V285 ✓ | V285 ✓ |
| 286 | Start8 | fecha-hora |  | V38 ✓ | V286 ✓ | V286 ✓ |
| 287 | Finish8 | fecha-hora |  | V39 ✓ | V287 ✓ | V287 ✓ |
| 288 | Start9 | fecha-hora |  | V40 ✓ | V288 ✓ | V288 ✓ |
| 289 | Finish9 | fecha-hora |  | V41 ✓ | V289 ✓ | V289 ✓ |
| 290 | Start10 | fecha-hora |  | V42 ✓ | V290 ✓ | V290 ✓ |
| 291 | Finish10 | fecha-hora |  | V43 ✓ | V291 ✓ | V291 ✓ |
| 292 | Flag11 | booleano |  | — | — | — |
| 293 | Flag12 | booleano |  | — | — | — |
| 294 | Flag13 | booleano |  | — | — | — |
| 295 | Flag14 | booleano |  | — | — | — |
| 296 | Flag15 | booleano |  | — | — | — |
| 297 | Flag16 | booleano |  | — | — | — |
| 298 | Flag17 | booleano |  | — | — | — |
| 299 | Flag18 | booleano |  | — | — | — |
| 300 | Flag19 | booleano |  | — | — | — |
| 301 | Flag20 | booleano |  | — | — | — |
| 302 | Number6 | número |  | V50 ✓ | V302 ✓ | V302 ✓ |
| 303 | Number7 | número |  | V51 ✓ | V303 ✓ | V303 ✓ |
| 304 | Number8 | número |  | V52 ✓ | V304 ✓ | V304 ✓ |
| 305 | Number9 | número |  | V53 ✓ | V305 ✓ | V305 ✓ |
| 306 | Number10 | número |  | V54 ✓ | V306 ✓ | V306 ✓ |
| 307 | Number11 | número |  | V110 ✓ | V307 ✓ | V307 ✓ |
| 308 | Number12 | número |  | V111 ✓ | V308 ✓ | V308 ✓ |
| 309 | Number13 | número |  | V112 ✓ | V309 ✓ | V309 ✓ |
| 310 | Number14 | número |  | V113 ✓ | V310 ✓ | V310 ✓ |
| 311 | Number15 | número |  | V114 ✓ | V311 ✓ | V311 ✓ |
| 312 | Number16 | número |  | V115 ✓ | V312 ✓ | V312 ✓ |
| 313 | Number17 | número |  | V116 ✓ | V313 ✓ | V313 ✓ |
| 314 | Number18 | número |  | V117 ✓ | V314 ✓ | V314 ✓ |
| 315 | Number19 | número |  | V118 ✓ | V315 ✓ | V315 ✓ |
| 316 | Number20 | número |  | V119 ✓ | V316 ✓ | V316 ✓ |
| 317 | Text11 | texto |  | V90 ✓ | V317 ✓ | V317 ✓ |
| 318 | Text12 | texto |  | V91 ✓ | V318 ✓ | V318 ✓ |
| 319 | Text13 | texto |  | V92 ✓ | V319 ✓ | V319 ✓ |
| 320 | Text14 | texto |  | V93 ✓ | V320 ✓ | V320 ✓ |
| 321 | Text15 | texto |  | V94 ✓ | V321 ✓ | V321 ✓ |
| 322 | Text16 | texto |  | V95 ✓ | V322 ✓ | V322 ✓ |
| 323 | Text17 | texto |  | V96 ✓ | V323 ✓ | V323 ✓ |
| 324 | Text18 | texto |  | V97 ✓ | V324 ✓ | V324 ✓ |
| 325 | Text19 | texto |  | V98 ✓ | V325 ✓ | V325 ✓ |
| 326 | Text20 | texto |  | V99 ✓ | V326 ✓ | V326 ✓ |
| 327 | Text21 | texto |  | V100 ✓ | V327 ✓ | V327 ✓ |
| 328 | Text22 | texto |  | V101 ✓ | V328 ✓ | V328 ✓ |
| 329 | Text23 | texto |  | V102 ✓ | V329 ✓ | V329 ✓ |
| 330 | Text24 | texto |  | V103 ✓ | V330 ✓ | V330 ✓ |
| 331 | Text25 | texto |  | V104 ✓ | V331 ✓ | V331 ✓ |
| 332 | Text26 | texto |  | V105 ✓ | V332 ✓ | V332 ✓ |
| 333 | Text27 | texto |  | V106 ✓ | V333 ✓ | V333 ✓ |
| 334 | Text28 | texto |  | V107 ✓ | V334 ✓ | V334 ✓ |
| 335 | Text29 | texto |  | V108 ✓ | V335 ✓ | V335 ✓ |
| 336 | Text30 | texto |  | V109 ✓ | V336 ✓ | V336 ✓ |
| 337 | Duration4 Units | unidad-tiempo |  | V62 ✓ | V337 ✓ | V337 ✓ |
| 338 | Duration5 Units | unidad-tiempo |  | V64 ✓ | V338 ✓ | V338 ✓ |
| 339 | Duration6 Units | unidad-tiempo |  | V66 ✓ | V339 ✓ | V339 ✓ |
| 340 | Duration7 Units | unidad-tiempo |  | V68 ✓ | V340 ✓ | V340 ✓ |
| 341 | Duration8 Units | unidad-tiempo |  | V70 ✓ | V341 ✓ | V341 ✓ |
| 342 | Duration9 Units | unidad-tiempo |  | V72 ✓ | V342 ✓ | V342 ✓ |
| 343 | Duration10 Units | unidad-tiempo |  | V74 ✓ | V343 ✓ | V343 ✓ |
| 349 | Resource Phonetics | texto |  | — | — | — |
| 360 | Index | entero32 |  | — | — | — |
| 366 | Assignment Delay | texto |  | — | — | — |
| 367 | Assignment Units | texto |  | — | — | — |
| 368 | Cost Rate Table | texto |  | — | — | — |
| 369 | Preleveled Start | fecha-hora |  | F0+136 ✓ | F0+136 ✓ | V369 ✓ |
| 370 | Preleveled Finish | fecha-hora |  | F0+140 ✓ | F0+140 ✓ | V370 ✓ |
| 372 | Summary Progress | fecha-hora |  | F0+156 | F0+156 | F0+114 |
| 387 | Summary Progress | fecha-hora |  | F0+156 ✓ | F0+156 ✓ | F0+114 ✓ |
| 396 | Estimated | booleano |  | — | — | — |
| 399 | Ignore Resource Calendar | booleano |  | — | — | — |
| 401 | Calendar Unique ID | entero32 |  | F0+160 ✓ | F0+160 ✓ | F0+118 ✓ |
| 402 | Task Calendar | texto |  | — | — | — |
| 403 | Duration1 Estimated | booleano |  | — | — | — |
| 404 | Duration2 Estimated | booleano |  | — | — | — |
| 405 | Duration3 Estimated | booleano |  | — | — | — |
| 406 | Duration4 Estimated | booleano |  | — | — | — |
| 407 | Duration5 Estimated | booleano |  | — | — | — |
| 408 | Duration6 Estimated | booleano |  | — | — | — |
| 409 | Duration7 Estimated | booleano |  | — | — | — |
| 410 | Duration8 Estimated | booleano |  | — | — | — |
| 411 | Duration9 Estimated | booleano |  | — | — | — |
| 412 | Duration10 Estimated | booleano |  | — | — | — |
| 413 | Baseline Duration Estimated | booleano |  | — | — | — |
| 416 | Outline Code1 | texto |  | — | — | — |
| 417 | Outline Code1 Index | entero32 |  | V123 ✓ | V417 ✓ | V417 ✓ |
| 418 | Outline Code2 | texto |  | — | — | — |
| 419 | Outline Code2 Index | entero32 |  | V124 ✓ | V419 ✓ | V419 ✓ |
| 420 | Outline Code3 | texto |  | — | — | — |
| 421 | Outline Code3 Index | entero32 |  | V125 ✓ | V421 ✓ | V421 ✓ |
| 422 | Outline Code4 | texto |  | — | — | — |
| 423 | Outline Code4 Index | entero32 |  | V126 ✓ | V423 ✓ | V423 ✓ |
| 424 | Outline Code5 | texto |  | — | — | — |
| 425 | Outline Code5 Index | entero32 |  | V127 ✓ | V425 ✓ | V425 ✓ |
| 426 | Outline Code6 | texto |  | — | — | — |
| 427 | Outline Code6 Index | entero32 |  | V128 ✓ | V427 ✓ | V427 ✓ |
| 428 | Outline Code7 | texto |  | — | — | — |
| 429 | Outline Code7 Index | entero32 |  | V129 ✓ | V429 ✓ | V429 ✓ |
| 430 | Outline Code8 | texto |  | — | — | — |
| 431 | Outline Code8 Index | entero32 |  | V130 ✓ | V431 ✓ | V431 ✓ |
| 432 | Outline Code9 | texto |  | — | — | — |
| 433 | Outline Code9 Index | entero32 |  | V131 ✓ | V433 ✓ | V433 ✓ |
| 434 | Outline Code10 | texto |  | — | — | — |
| 435 | Outline Code10 Index | entero32 |  | V132 ✓ | V435 ✓ | V435 ✓ |
| 437 | Deadline | fecha-hora |  | F0+164 ✓ | F0+164 ✓ | F0+122 ✓ |
| 438 | Start Slack | duración | 181 | F0+28 ✓ | F0+28 ✓ | F0+28 ✓ |
| 439 | Finish Slack | duración | 181 | F0+32 ✓ | F0+32 ✓ | F0+32 ✓ |
| 441 | VAC | moneda |  | — | — | — |
| 446 | Group By Summary | texto |  | — | — | — |
| 449 | WBS Predecessors | lista-vínculos |  | — | — | — |
| 450 | WBS Successors | lista-vínculos |  | — | — | — |
| 451 | Resource Type | texto |  | — | — | — |
| 452 | Hyperlink Screen Tip | texto |  | — | — | — |
| 458 | Subproject Tasks UniqueID Offset | entero32 |  | V8 ✓ | V458 ✓ | V458 ✓ |
| 480 | Baseline Fixed Cost | moneda |  | F0+256 ✓ | F0+256 ✓ | F0+198 ✓ |
| 481 | Enterprise Data | binario |  | V163 ✓ | V481 ✓ | V481 ✓ |
| 482 | Baseline1 Start | fecha-hora |  | — | V482 ✓ | V1302 ✗ |
| 483 | Baseline1 Finish | fecha-hora |  | — | V483 ✓ | V1303 ✗ |
| 484 | Baseline1 Cost | moneda |  | — | V484 ✓ | V484 ✓ |
| 485 | Baseline1 Work | trabajo |  | — | V485 ✓ | V485 ✓ |
| 487 | Baseline1 Duration | duración |  | — | V487 ✓ | V1304 ✗ |
| 488 | Baseline1 Duration Units | unidad-tiempo |  | — | V488 ✓ | V488 ✓ |
| 489 | Baseline1 Fixed Cost | moneda |  | — | V489 ✓ | V489 ✓ |
| 493 | Baseline2 Start | fecha-hora |  | — | V493 ✓ | V1305 ✗ |
| 494 | Baseline2 Finish | fecha-hora |  | — | V494 ✓ | V1306 ✗ |
| 495 | Baseline2 Cost | moneda |  | — | V495 ✓ | V495 ✓ |
| 496 | Baseline2 Work | trabajo |  | — | V496 ✓ | V496 ✓ |
| 498 | Baseline2 Duration | duración |  | — | V498 ✓ | V1307 ✗ |
| 499 | Baseline2 Duration Units | unidad-tiempo |  | — | V499 ✓ | V499 ✓ |
| 500 | Baseline2 Fixed Cost | moneda |  | — | V500 ✓ | V500 ✓ |
| 504 | Baseline3 Start | fecha-hora |  | — | V504 ✓ | V1308 ✗ |
| 505 | Baseline3 Finish | fecha-hora |  | — | V505 ✓ | V1309 ✗ |
| 506 | Baseline3 Cost | moneda |  | — | V506 ✓ | V506 ✓ |
| 507 | Baseline3 Work | trabajo |  | — | V507 ✓ | V507 ✓ |
| 509 | Baseline3 Duration | duración |  | — | V509 ✓ | V1310 ✗ |
| 510 | Baseline3 Duration Units | unidad-tiempo |  | — | V510 ✓ | V510 ✓ |
| 511 | Baseline3 Fixed Cost | moneda |  | — | V511 ✓ | V511 ✓ |
| 515 | Baseline4 Start | fecha-hora |  | — | V515 ✓ | V1311 ✗ |
| 516 | Baseline4 Finish | fecha-hora |  | — | V516 ✓ | V1312 ✗ |
| 517 | Baseline4 Cost | moneda |  | — | V517 ✓ | V517 ✓ |
| 518 | Baseline4 Work | trabajo |  | — | V518 ✓ | V518 ✓ |
| 520 | Baseline4 Duration | duración |  | — | V520 ✓ | V1313 ✗ |
| 521 | Baseline4 Duration Units | unidad-tiempo |  | — | V521 ✓ | V521 ✓ |
| 522 | Baseline4 Fixed Cost | moneda |  | — | V522 ✓ | V522 ✓ |
| 526 | Baseline5 Start | fecha-hora |  | — | V526 ✓ | V1314 ✗ |
| 527 | Baseline5 Finish | fecha-hora |  | — | V527 ✓ | V1315 ✗ |
| 528 | Baseline5 Cost | moneda |  | — | V528 ✓ | V528 ✓ |
| 529 | Baseline5 Work | trabajo |  | — | V529 ✓ | V529 ✓ |
| 531 | Baseline5 Duration | duración |  | — | V531 ✓ | V1316 ✗ |
| 532 | Baseline5 Duration Units | unidad-tiempo |  | — | V532 ✓ | V532 ✓ |
| 533 | Baseline5 Fixed Cost | moneda |  | — | V533 ✓ | V533 ✓ |
| 537 | Cpi | número |  | — | — | — |
| 538 | Spi | número |  | — | — | — |
| 539 | CVpercent | porcentaje |  | — | — | — |
| 540 | SVpercent | porcentaje |  | — | — | — |
| 541 | Eac | moneda |  | — | — | — |
| 542 | Tcpi | número |  | — | — | — |
| 543 | Status | texto |  | — | — | — |
| 544 | Baseline6 Start | fecha-hora |  | — | V544 ✓ | V1317 ✗ |
| 545 | Baseline6 Finish | fecha-hora |  | — | V545 ✓ | V1318 ✗ |
| 546 | Baseline6 Cost | moneda |  | — | V546 ✓ | V546 ✓ |
| 547 | Baseline6 Work | trabajo |  | — | V547 ✓ | V547 ✓ |
| 549 | Baseline6 Duration | duración |  | — | V549 ✓ | V1319 ✗ |
| 550 | Baseline6 Duration Units | unidad-tiempo |  | — | V550 ✓ | V550 ✓ |
| 551 | Baseline6 Fixed Cost | moneda |  | — | V551 ✓ | V551 ✓ |
| 555 | Baseline7 Start | fecha-hora |  | — | V555 ✓ | V1320 ✗ |
| 556 | Baseline7 Finish | fecha-hora |  | — | V556 ✓ | V1321 ✗ |
| 557 | Baseline7 Cost | moneda |  | — | V557 ✓ | V557 ✓ |
| 558 | Baseline7 Work | trabajo |  | — | V558 ✓ | V558 ✓ |
| 560 | Baseline7 Duration | duración |  | — | V560 ✓ | V1322 ✗ |
| 561 | Baseline7 Duration Units | unidad-tiempo |  | — | V561 ✓ | V561 ✓ |
| 562 | Baseline7 Fixed Cost | moneda |  | — | V562 ✓ | V562 ✓ |
| 566 | Baseline8 Start | fecha-hora |  | — | V566 ✓ | V1323 ✗ |
| 567 | Baseline8 Finish | fecha-hora |  | — | V567 ✓ | V1324 ✗ |
| 568 | Baseline8 Cost | moneda |  | — | V568 ✓ | V568 ✓ |
| 569 | Baseline8 Work | trabajo |  | — | V569 ✓ | V569 ✓ |
| 571 | Baseline8 Duration | duración |  | — | V571 ✓ | V1325 ✗ |
| 572 | Baseline8 Duration Units | unidad-tiempo |  | — | V572 ✓ | V572 ✓ |
| 573 | Baseline8 Fixed Cost | moneda |  | — | V573 ✓ | V573 ✓ |
| 577 | Baseline9 Start | fecha-hora |  | — | V577 ✓ | V1326 ✗ |
| 578 | Baseline9 Finish | fecha-hora |  | — | V578 ✓ | V1327 ✗ |
| 579 | Baseline9 Cost | moneda |  | — | V579 ✓ | V579 ✓ |
| 580 | Baseline9 Work | trabajo |  | — | V580 ✓ | V580 ✓ |
| 582 | Baseline9 Duration | duración |  | — | V582 ✓ | V1328 ✗ |
| 583 | Baseline9 Duration Units | unidad-tiempo |  | — | V583 ✓ | V583 ✓ |
| 584 | Baseline9 Fixed Cost | moneda |  | — | V584 ✓ | V584 ✓ |
| 588 | Baseline10 Start | fecha-hora |  | — | V588 ✓ | V1329 ✗ |
| 589 | Baseline10 Finish | fecha-hora |  | — | V589 ✓ | V1330 ✗ |
| 590 | Baseline10 Cost | moneda |  | — | V590 ✓ | V590 ✓ |
| 591 | Baseline10 Work | trabajo |  | — | V591 ✓ | V591 ✓ |
| 593 | Baseline10 Duration | duración |  | — | V593 ✓ | V1331 ✗ |
| 594 | Baseline10 Duration Units | unidad-tiempo |  | — | V594 ✓ | V594 ✓ |
| 595 | Baseline10 Fixed Cost | moneda |  | — | V595 ✓ | V595 ✓ |
| 599 | Enterprise Cost1 | moneda |  | — | V599 ✓ | V599 ✓ |
| 600 | Enterprise Cost2 | moneda |  | — | V600 ✓ | V600 ✓ |
| 601 | Enterprise Cost3 | moneda |  | — | V601 ✓ | V601 ✓ |
| 602 | Enterprise Cost4 | moneda |  | — | V602 ✓ | V602 ✓ |
| 603 | Enterprise Cost5 | moneda |  | — | V603 ✓ | V603 ✓ |
| 604 | Enterprise Cost6 | moneda |  | — | V604 ✓ | V604 ✓ |
| 605 | Enterprise Cost7 | moneda |  | — | V605 ✓ | V605 ✓ |
| 606 | Enterprise Cost8 | moneda |  | — | V606 ✓ | V606 ✓ |
| 607 | Enterprise Cost9 | moneda |  | — | V607 ✓ | V607 ✓ |
| 608 | Enterprise Cost10 | moneda |  | — | V608 ✓ | V608 ✓ |
| 609 | Enterprise Date1 | fecha-hora |  | — | V609 ✓ | V609 ✓ |
| 610 | Enterprise Date2 | fecha-hora |  | — | V610 ✓ | V610 ✓ |
| 611 | Enterprise Date3 | fecha-hora |  | — | V611 ✓ | V611 ✓ |
| 612 | Enterprise Date4 | fecha-hora |  | — | V612 ✓ | V612 ✓ |
| 613 | Enterprise Date5 | fecha-hora |  | — | V613 ✓ | V613 ✓ |
| 614 | Enterprise Date6 | fecha-hora |  | — | V614 ✓ | V614 ✓ |
| 615 | Enterprise Date7 | fecha-hora |  | — | V615 ✓ | V615 ✓ |
| 616 | Enterprise Date8 | fecha-hora |  | — | V616 ✓ | V616 ✓ |
| 617 | Enterprise Date9 | fecha-hora |  | — | V617 ✓ | V617 ✓ |
| 618 | Enterprise Date10 | fecha-hora |  | — | V618 ✓ | V618 ✓ |
| 619 | Enterprise Date11 | fecha-hora |  | — | V619 ✓ | V619 ✓ |
| 620 | Enterprise Date12 | fecha-hora |  | — | V620 ✓ | V620 ✓ |
| 621 | Enterprise Date13 | fecha-hora |  | — | V621 ✓ | V621 ✓ |
| 622 | Enterprise Date14 | fecha-hora |  | — | V622 ✓ | V622 ✓ |
| 623 | Enterprise Date15 | fecha-hora |  | — | V623 ✓ | V623 ✓ |
| 624 | Enterprise Date16 | fecha-hora |  | — | V624 ✓ | V624 ✓ |
| 625 | Enterprise Date17 | fecha-hora |  | — | V625 ✓ | V625 ✓ |
| 626 | Enterprise Date18 | fecha-hora |  | — | V626 ✓ | V626 ✓ |
| 627 | Enterprise Date19 | fecha-hora |  | — | V627 ✓ | V627 ✓ |
| 628 | Enterprise Date20 | fecha-hora |  | — | V628 ✓ | V628 ✓ |
| 629 | Enterprise Date21 | fecha-hora |  | — | V629 ✓ | V629 ✓ |
| 630 | Enterprise Date22 | fecha-hora |  | — | V630 ✓ | V630 ✓ |
| 631 | Enterprise Date23 | fecha-hora |  | — | V631 ✓ | V631 ✓ |
| 632 | Enterprise Date24 | fecha-hora |  | — | V632 ✓ | V632 ✓ |
| 633 | Enterprise Date25 | fecha-hora |  | — | V633 ✓ | V633 ✓ |
| 634 | Enterprise Date26 | fecha-hora |  | — | V634 ✓ | V634 ✓ |
| 635 | Enterprise Date27 | fecha-hora |  | — | V635 ✓ | V635 ✓ |
| 636 | Enterprise Date28 | fecha-hora |  | — | V636 ✓ | V636 ✓ |
| 637 | Enterprise Date29 | fecha-hora |  | — | V637 ✓ | V637 ✓ |
| 638 | Enterprise Date30 | fecha-hora |  | — | V638 ✓ | V638 ✓ |
| 639 | Enterprise Duration1 | duración |  | — | V639 ✓ | V639 ✓ |
| 640 | Enterprise Duration2 | duración |  | — | V640 ✓ | V640 ✓ |
| 641 | Enterprise Duration3 | duración |  | — | V641 ✓ | V641 ✓ |
| 642 | Enterprise Duration4 | duración |  | — | V642 ✓ | V642 ✓ |
| 643 | Enterprise Duration5 | duración |  | — | V643 ✓ | V643 ✓ |
| 644 | Enterprise Duration6 | duración |  | — | V644 ✓ | V644 ✓ |
| 645 | Enterprise Duration7 | duración |  | — | V645 ✓ | V645 ✓ |
| 646 | Enterprise Duration8 | duración |  | — | V646 ✓ | V646 ✓ |
| 647 | Enterprise Duration9 | duración |  | — | V647 ✓ | V647 ✓ |
| 648 | Enterprise Duration10 | duración |  | — | V648 ✓ | V648 ✓ |
| 649 | Enterprise Duration1 Units | unidad-tiempo |  | — | V649 ✓ | V649 ✓ |
| 650 | Enterprise Duration2 Units | unidad-tiempo |  | — | V650 ✓ | V650 ✓ |
| 651 | Enterprise Duration3 Units | unidad-tiempo |  | — | V651 ✓ | V651 ✓ |
| 652 | Enterprise Duration4 Units | unidad-tiempo |  | — | V652 ✓ | V652 ✓ |
| 653 | Enterprise Duration5 Units | unidad-tiempo |  | — | V653 ✓ | V653 ✓ |
| 654 | Enterprise Duration6 Units | unidad-tiempo |  | — | V654 ✓ | V654 ✓ |
| 655 | Enterprise Duration7 Units | unidad-tiempo |  | — | V655 ✓ | V655 ✓ |
| 656 | Enterprise Duration8 Units | unidad-tiempo |  | — | V656 ✓ | V656 ✓ |
| 657 | Enterprise Duration9 Units | unidad-tiempo |  | — | V657 ✓ | V657 ✓ |
| 658 | Enterprise Duration10 Units | unidad-tiempo |  | — | V658 ✓ | V658 ✓ |
| 659 | Enterprise Flag1 | booleano |  | — | — | — |
| 660 | Enterprise Flag2 | booleano |  | — | — | — |
| 661 | Enterprise Flag3 | booleano |  | — | — | — |
| 662 | Enterprise Flag4 | booleano |  | — | — | — |
| 663 | Enterprise Flag5 | booleano |  | — | — | — |
| 664 | Enterprise Flag6 | booleano |  | — | — | — |
| 665 | Enterprise Flag7 | booleano |  | — | — | — |
| 666 | Enterprise Flag8 | booleano |  | — | — | — |
| 667 | Enterprise Flag9 | booleano |  | — | — | — |
| 668 | Enterprise Flag10 | booleano |  | — | — | — |
| 669 | Enterprise Flag11 | booleano |  | — | — | — |
| 670 | Enterprise Flag12 | booleano |  | — | — | — |
| 671 | Enterprise Flag13 | booleano |  | — | — | — |
| 672 | Enterprise Flag14 | booleano |  | — | — | — |
| 673 | Enterprise Flag15 | booleano |  | — | — | — |
| 674 | Enterprise Flag16 | booleano |  | — | — | — |
| 675 | Enterprise Flag17 | booleano |  | — | — | — |
| 676 | Enterprise Flag18 | booleano |  | — | — | — |
| 677 | Enterprise Flag19 | booleano |  | — | — | — |
| 678 | Enterprise Flag20 | booleano |  | — | — | — |
| 699 | Enterprise Number1 | número |  | — | V699 ✓ | V699 ✓ |
| 700 | Enterprise Number2 | número |  | — | V700 ✓ | V700 ✓ |
| 701 | Enterprise Number3 | número |  | — | V701 ✓ | V701 ✓ |
| 702 | Enterprise Number4 | número |  | — | V702 ✓ | V702 ✓ |
| 703 | Enterprise Number5 | número |  | — | V703 ✓ | V703 ✓ |
| 704 | Enterprise Number6 | número |  | — | V704 ✓ | V704 ✓ |
| 705 | Enterprise Number7 | número |  | — | V705 ✓ | V705 ✓ |
| 706 | Enterprise Number8 | número |  | — | V706 ✓ | V706 ✓ |
| 707 | Enterprise Number9 | número |  | — | V707 ✓ | V707 ✓ |
| 708 | Enterprise Number10 | número |  | — | V708 ✓ | V708 ✓ |
| 709 | Enterprise Number11 | número |  | — | V709 ✓ | V709 ✓ |
| 710 | Enterprise Number12 | número |  | — | V710 ✓ | V710 ✓ |
| 711 | Enterprise Number13 | número |  | — | V711 ✓ | V711 ✓ |
| 712 | Enterprise Number14 | número |  | — | V712 ✓ | V712 ✓ |
| 713 | Enterprise Number15 | número |  | — | V713 ✓ | V713 ✓ |
| 714 | Enterprise Number16 | número |  | — | V714 ✓ | V714 ✓ |
| 715 | Enterprise Number17 | número |  | — | V715 ✓ | V715 ✓ |
| 716 | Enterprise Number18 | número |  | — | V716 ✓ | V716 ✓ |
| 717 | Enterprise Number19 | número |  | — | V717 ✓ | V717 ✓ |
| 718 | Enterprise Number20 | número |  | — | V718 ✓ | V718 ✓ |
| 719 | Enterprise Number21 | número |  | — | V719 ✓ | V719 ✓ |
| 720 | Enterprise Number22 | número |  | — | V720 ✓ | V720 ✓ |
| 721 | Enterprise Number23 | número |  | — | V721 ✓ | V721 ✓ |
| 722 | Enterprise Number24 | número |  | — | V722 ✓ | V722 ✓ |
| 723 | Enterprise Number25 | número |  | — | V723 ✓ | V723 ✓ |
| 724 | Enterprise Number26 | número |  | — | V724 ✓ | V724 ✓ |
| 725 | Enterprise Number27 | número |  | — | V725 ✓ | V725 ✓ |
| 726 | Enterprise Number28 | número |  | — | V726 ✓ | V726 ✓ |
| 727 | Enterprise Number29 | número |  | — | V727 ✓ | V727 ✓ |
| 728 | Enterprise Number30 | número |  | — | V728 ✓ | V728 ✓ |
| 729 | Enterprise Number31 | número |  | — | V729 ✓ | V729 ✓ |
| 730 | Enterprise Number32 | número |  | — | V730 ✓ | V730 ✓ |
| 731 | Enterprise Number33 | número |  | — | V731 ✓ | V731 ✓ |
| 732 | Enterprise Number34 | número |  | — | V732 ✓ | V732 ✓ |
| 733 | Enterprise Number35 | número |  | — | V733 ✓ | V733 ✓ |
| 734 | Enterprise Number36 | número |  | — | V734 ✓ | V734 ✓ |
| 735 | Enterprise Number37 | número |  | — | V735 ✓ | V735 ✓ |
| 736 | Enterprise Number38 | número |  | — | V736 ✓ | V736 ✓ |
| 737 | Enterprise Number39 | número |  | — | V737 ✓ | V737 ✓ |
| 738 | Enterprise Number40 | número |  | — | V738 ✓ | V738 ✓ |
| 739 | Enterprise Outline Code1 | texto |  | — | — | — |
| 741 | Enterprise Outline Code2 | texto |  | — | — | — |
| 743 | Enterprise Outline Code3 | texto |  | — | — | — |
| 745 | Enterprise Outline Code4 | texto |  | — | — | — |
| 747 | Enterprise Outline Code5 | texto |  | — | — | — |
| 749 | Enterprise Outline Code6 | texto |  | — | — | — |
| 751 | Enterprise Outline Code7 | texto |  | — | — | — |
| 753 | Enterprise Outline Code8 | texto |  | — | — | — |
| 755 | Enterprise Outline Code9 | texto |  | — | — | — |
| 757 | Enterprise Outline Code10 | texto |  | — | — | — |
| 759 | Enterprise Outline Code11 | texto |  | — | — | — |
| 761 | Enterprise Outline Code12 | texto |  | — | — | — |
| 763 | Enterprise Outline Code13 | texto |  | — | — | — |
| 765 | Enterprise Outline Code14 | texto |  | — | — | — |
| 767 | Enterprise Outline Code15 | texto |  | — | — | — |
| 769 | Enterprise Outline Code16 | texto |  | — | — | — |
| 771 | Enterprise Outline Code17 | texto |  | — | — | — |
| 773 | Enterprise Outline Code18 | texto |  | — | — | — |
| 775 | Enterprise Outline Code19 | texto |  | — | — | — |
| 777 | Enterprise Outline Code20 | texto |  | — | — | — |
| 779 | Enterprise Outline Code21 | texto |  | — | — | — |
| 781 | Enterprise Outline Code22 | texto |  | — | — | — |
| 783 | Enterprise Outline Code23 | texto |  | — | — | — |
| 785 | Enterprise Outline Code24 | texto |  | — | — | — |
| 787 | Enterprise Outline Code25 | texto |  | — | — | — |
| 789 | Enterprise Outline Code26 | texto |  | — | — | — |
| 791 | Enterprise Outline Code27 | texto |  | — | — | — |
| 793 | Enterprise Outline Code28 | texto |  | — | — | — |
| 795 | Enterprise Outline Code29 | texto |  | — | — | — |
| 797 | Enterprise Outline Code30 | texto |  | — | — | — |
| 799 | Enterprise Text1 | texto |  | — | V799 ✓ | V799 ✓ |
| 800 | Enterprise Text2 | texto |  | — | V800 ✓ | V800 ✓ |
| 801 | Enterprise Text3 | texto |  | — | V801 ✓ | V801 ✓ |
| 802 | Enterprise Text4 | texto |  | — | V802 ✓ | V802 ✓ |
| 803 | Enterprise Text5 | texto |  | — | V803 ✓ | V803 ✓ |
| 804 | Enterprise Text6 | texto |  | — | V804 ✓ | V804 ✓ |
| 805 | Enterprise Text7 | texto |  | — | V805 ✓ | V805 ✓ |
| 806 | Enterprise Text8 | texto |  | — | V806 ✓ | V806 ✓ |
| 807 | Enterprise Text9 | texto |  | — | V807 ✓ | V807 ✓ |
| 808 | Enterprise Text10 | texto |  | — | V808 ✓ | V808 ✓ |
| 809 | Enterprise Text11 | texto |  | — | V809 ✓ | V809 ✓ |
| 810 | Enterprise Text12 | texto |  | — | V810 ✓ | V810 ✓ |
| 811 | Enterprise Text13 | texto |  | — | V811 ✓ | V811 ✓ |
| 812 | Enterprise Text14 | texto |  | — | V812 ✓ | V812 ✓ |
| 813 | Enterprise Text15 | texto |  | — | V813 ✓ | V813 ✓ |
| 814 | Enterprise Text16 | texto |  | — | V814 ✓ | V814 ✓ |
| 815 | Enterprise Text17 | texto |  | — | V815 ✓ | V815 ✓ |
| 816 | Enterprise Text18 | texto |  | — | V816 ✓ | V816 ✓ |
| 817 | Enterprise Text19 | texto |  | — | V817 ✓ | V817 ✓ |
| 818 | Enterprise Text20 | texto |  | — | V818 ✓ | V818 ✓ |
| 819 | Enterprise Text21 | texto |  | — | V819 ✓ | V819 ✓ |
| 820 | Enterprise Text22 | texto |  | — | V820 ✓ | V820 ✓ |
| 821 | Enterprise Text23 | texto |  | — | V821 ✓ | V821 ✓ |
| 822 | Enterprise Text24 | texto |  | — | V822 ✓ | V822 ✓ |
| 823 | Enterprise Text25 | texto |  | — | V823 ✓ | V823 ✓ |
| 824 | Enterprise Text26 | texto |  | — | V824 ✓ | V824 ✓ |
| 825 | Enterprise Text27 | texto |  | — | V825 ✓ | V825 ✓ |
| 826 | Enterprise Text28 | texto |  | — | V826 ✓ | V826 ✓ |
| 827 | Enterprise Text29 | texto |  | — | V827 ✓ | V827 ✓ |
| 828 | Enterprise Text30 | texto |  | — | V828 ✓ | V828 ✓ |
| 829 | Enterprise Text31 | texto |  | — | V829 ✓ | V829 ✓ |
| 830 | Enterprise Text32 | texto |  | — | V830 ✓ | V830 ✓ |
| 831 | Enterprise Text33 | texto |  | — | V831 ✓ | V831 ✓ |
| 832 | Enterprise Text34 | texto |  | — | V832 ✓ | V832 ✓ |
| 833 | Enterprise Text35 | texto |  | — | V833 ✓ | V833 ✓ |
| 834 | Enterprise Text36 | texto |  | — | V834 ✓ | V834 ✓ |
| 835 | Enterprise Text37 | texto |  | — | V835 ✓ | V835 ✓ |
| 836 | Enterprise Text38 | texto |  | — | V836 ✓ | V836 ✓ |
| 837 | Enterprise Text39 | texto |  | — | V837 ✓ | V837 ✓ |
| 838 | Enterprise Text40 | texto |  | — | V838 ✓ | V838 ✓ |
| 839 | Baseline1 Duration Estimated | booleano |  | — | — | — |
| 840 | Baseline2 Duration Estimated | booleano |  | — | — | — |
| 841 | Baseline3 Duration Estimated | booleano |  | — | — | — |
| 842 | Baseline4 Duration Estimated | booleano |  | — | — | — |
| 843 | Baseline5 Duration Estimated | booleano |  | — | — | — |
| 844 | Baseline6 Duration Estimated | booleano |  | — | — | — |
| 845 | Baseline7 Duration Estimated | booleano |  | — | — | — |
| 846 | Baseline8 Duration Estimated | booleano |  | — | — | — |
| 847 | Baseline9 Duration Estimated | booleano |  | — | — | — |
| 848 | Baseline10 Duration Estimated | booleano |  | — | — | — |
| 849 | Enterprise Project Cost1 | moneda |  | — | V849 ✓ | V849 ✓ |
| 850 | Enterprise Project Cost2 | moneda |  | — | V850 ✓ | V850 ✓ |
| 851 | Enterprise Project Cost3 | moneda |  | — | V851 ✓ | V851 ✓ |
| 852 | Enterprise Project Cost4 | moneda |  | — | V852 ✓ | V852 ✓ |
| 853 | Enterprise Project Cost5 | moneda |  | — | V853 ✓ | V853 ✓ |
| 854 | Enterprise Project Cost6 | moneda |  | — | V854 ✓ | V854 ✓ |
| 855 | Enterprise Project Cost7 | moneda |  | — | V855 ✓ | V855 ✓ |
| 856 | Enterprise Project Cost8 | moneda |  | — | V856 ✓ | V856 ✓ |
| 857 | Enterprise Project Cost9 | moneda |  | — | V857 ✓ | V857 ✓ |
| 858 | Enterprise Project Cost10 | moneda |  | — | V858 ✓ | V858 ✓ |
| 859 | Enterprise Project Date1 | fecha-hora |  | — | V859 ✓ | V859 ✓ |
| 860 | Enterprise Project Date2 | fecha-hora |  | — | V860 ✓ | V860 ✓ |
| 861 | Enterprise Project Date3 | fecha-hora |  | — | V861 ✓ | V861 ✓ |
| 862 | Enterprise Project Date4 | fecha-hora |  | — | V862 ✓ | V862 ✓ |
| 863 | Enterprise Project Date5 | fecha-hora |  | — | V863 ✓ | V863 ✓ |
| 864 | Enterprise Project Date6 | fecha-hora |  | — | V864 ✓ | V864 ✓ |
| 865 | Enterprise Project Date7 | fecha-hora |  | — | V865 ✓ | V865 ✓ |
| 866 | Enterprise Project Date8 | fecha-hora |  | — | V866 ✓ | V866 ✓ |
| 867 | Enterprise Project Date9 | fecha-hora |  | — | V867 ✓ | V867 ✓ |
| 868 | Enterprise Project Date10 | fecha-hora |  | — | V868 ✓ | V868 ✓ |
| 869 | Enterprise Project Date11 | fecha-hora |  | — | V869 ✓ | V869 ✓ |
| 870 | Enterprise Project Date12 | fecha-hora |  | — | V870 ✓ | V870 ✓ |
| 871 | Enterprise Project Date13 | fecha-hora |  | — | V871 ✓ | V871 ✓ |
| 872 | Enterprise Project Date14 | fecha-hora |  | — | V872 ✓ | V872 ✓ |
| 873 | Enterprise Project Date15 | fecha-hora |  | — | V873 ✓ | V873 ✓ |
| 874 | Enterprise Project Date16 | fecha-hora |  | — | V874 ✓ | V874 ✓ |
| 875 | Enterprise Project Date17 | fecha-hora |  | — | V875 ✓ | V875 ✓ |
| 876 | Enterprise Project Date18 | fecha-hora |  | — | V876 ✓ | V876 ✓ |
| 877 | Enterprise Project Date19 | fecha-hora |  | — | V877 ✓ | V877 ✓ |
| 878 | Enterprise Project Date20 | fecha-hora |  | — | V878 ✓ | V878 ✓ |
| 879 | Enterprise Project Date21 | fecha-hora |  | — | V879 ✓ | V879 ✓ |
| 880 | Enterprise Project Date22 | fecha-hora |  | — | V880 ✓ | V880 ✓ |
| 881 | Enterprise Project Date23 | fecha-hora |  | — | V881 ✓ | V881 ✓ |
| 882 | Enterprise Project Date24 | fecha-hora |  | — | V882 ✓ | V882 ✓ |
| 883 | Enterprise Project Date25 | fecha-hora |  | — | V883 ✓ | V883 ✓ |
| 884 | Enterprise Project Date26 | fecha-hora |  | — | V884 ✓ | V884 ✓ |
| 885 | Enterprise Project Date27 | fecha-hora |  | — | V885 ✓ | V885 ✓ |
| 886 | Enterprise Project Date28 | fecha-hora |  | — | V886 ✓ | V886 ✓ |
| 887 | Enterprise Project Date29 | fecha-hora |  | — | V887 ✓ | V887 ✓ |
| 888 | Enterprise Project Date30 | fecha-hora |  | — | V888 ✓ | V888 ✓ |
| 889 | Enterprise Project Duration1 | duración |  | — | V889 ✓ | V889 ✓ |
| 890 | Enterprise Project Duration2 | duración |  | — | V890 ✓ | V890 ✓ |
| 891 | Enterprise Project Duration3 | duración |  | — | V891 ✓ | V891 ✓ |
| 892 | Enterprise Project Duration4 | duración |  | — | V892 ✓ | V892 ✓ |
| 893 | Enterprise Project Duration5 | duración |  | — | V893 ✓ | V893 ✓ |
| 894 | Enterprise Project Duration6 | duración |  | — | V894 ✓ | V894 ✓ |
| 895 | Enterprise Project Duration7 | duración |  | — | V895 ✓ | V895 ✓ |
| 896 | Enterprise Project Duration8 | duración |  | — | V896 ✓ | V896 ✓ |
| 897 | Enterprise Project Duration9 | duración |  | — | V897 ✓ | V897 ✓ |
| 898 | Enterprise Project Duration10 | duración |  | — | V898 ✓ | V898 ✓ |
| 909 | Enterprise Project Outline Code1 | texto |  | — | — | — |
| 910 | Enterprise Project Outline Code2 | texto |  | — | — | — |
| 911 | Enterprise Project Outline Code3 | texto |  | — | — | — |
| 912 | Enterprise Project Outline Code4 | texto |  | — | — | — |
| 913 | Enterprise Project Outline Code5 | texto |  | — | — | — |
| 914 | Enterprise Project Outline Code6 | texto |  | — | — | — |
| 915 | Enterprise Project Outline Code7 | texto |  | — | — | — |
| 916 | Enterprise Project Outline Code8 | texto |  | — | — | — |
| 917 | Enterprise Project Outline Code9 | texto |  | — | — | — |
| 918 | Enterprise Project Outline Code10 | texto |  | — | — | — |
| 919 | Enterprise Project Outline Code11 | texto |  | — | — | — |
| 920 | Enterprise Project Outline Code12 | texto |  | — | — | — |
| 921 | Enterprise Project Outline Code13 | texto |  | — | — | — |
| 922 | Enterprise Project Outline Code14 | texto |  | — | — | — |
| 923 | Enterprise Project Outline Code15 | texto |  | — | — | — |
| 924 | Enterprise Project Outline Code16 | texto |  | — | — | — |
| 925 | Enterprise Project Outline Code17 | texto |  | — | — | — |
| 926 | Enterprise Project Outline Code18 | texto |  | — | — | — |
| 927 | Enterprise Project Outline Code19 | texto |  | — | — | — |
| 928 | Enterprise Project Outline Code20 | texto |  | — | — | — |
| 929 | Enterprise Project Outline Code21 | texto |  | — | — | — |
| 930 | Enterprise Project Outline Code22 | texto |  | — | — | — |
| 931 | Enterprise Project Outline Code23 | texto |  | — | — | — |
| 932 | Enterprise Project Outline Code24 | texto |  | — | — | — |
| 933 | Enterprise Project Outline Code25 | texto |  | — | — | — |
| 934 | Enterprise Project Outline Code26 | texto |  | — | — | — |
| 935 | Enterprise Project Outline Code27 | texto |  | — | — | — |
| 936 | Enterprise Project Outline Code28 | texto |  | — | — | — |
| 937 | Enterprise Project Outline Code29 | texto |  | — | — | — |
| 938 | Enterprise Project Outline Code30 | texto |  | — | — | — |
| 969 | Enterprise Project Flag1 | booleano |  | — | — | — |
| 970 | Enterprise Project Flag2 | booleano |  | — | — | — |
| 971 | Enterprise Project Flag3 | booleano |  | — | — | — |
| 972 | Enterprise Project Flag4 | booleano |  | — | — | — |
| 973 | Enterprise Project Flag5 | booleano |  | — | — | — |
| 974 | Enterprise Project Flag6 | booleano |  | — | — | — |
| 975 | Enterprise Project Flag7 | booleano |  | — | — | — |
| 976 | Enterprise Project Flag8 | booleano |  | — | — | — |
| 977 | Enterprise Project Flag9 | booleano |  | — | — | — |
| 978 | Enterprise Project Flag10 | booleano |  | — | — | — |
| 979 | Enterprise Project Flag11 | booleano |  | — | — | — |
| 980 | Enterprise Project Flag12 | booleano |  | — | — | — |
| 981 | Enterprise Project Flag13 | booleano |  | — | — | — |
| 982 | Enterprise Project Flag14 | booleano |  | — | — | — |
| 983 | Enterprise Project Flag15 | booleano |  | — | — | — |
| 984 | Enterprise Project Flag16 | booleano |  | — | — | — |
| 985 | Enterprise Project Flag17 | booleano |  | — | — | — |
| 986 | Enterprise Project Flag18 | booleano |  | — | — | — |
| 987 | Enterprise Project Flag19 | booleano |  | — | — | — |
| 988 | Enterprise Project Flag20 | booleano |  | — | — | — |
| 1009 | Enterprise Project Number1 | número |  | — | V1009 ✓ | V1009 ✓ |
| 1010 | Enterprise Project Number2 | número |  | — | V1010 ✓ | V1010 ✓ |
| 1011 | Enterprise Project Number3 | número |  | — | V1011 ✓ | V1011 ✓ |
| 1012 | Enterprise Project Number4 | número |  | — | V1012 ✓ | V1012 ✓ |
| 1013 | Enterprise Project Number5 | número |  | — | V1013 ✓ | V1013 ✓ |
| 1014 | Enterprise Project Number6 | número |  | — | V1014 ✓ | V1014 ✓ |
| 1015 | Enterprise Project Number7 | número |  | — | V1015 ✓ | V1015 ✓ |
| 1016 | Enterprise Project Number8 | número |  | — | V1016 ✓ | V1016 ✓ |
| 1017 | Enterprise Project Number9 | número |  | — | V1017 ✓ | V1017 ✓ |
| 1018 | Enterprise Project Number10 | número |  | — | V1018 ✓ | V1018 ✓ |
| 1019 | Enterprise Project Number11 | número |  | — | V1019 ✓ | V1019 ✓ |
| 1020 | Enterprise Project Number12 | número |  | — | V1020 ✓ | V1020 ✓ |
| 1021 | Enterprise Project Number13 | número |  | — | V1021 ✓ | V1021 ✓ |
| 1022 | Enterprise Project Number14 | número |  | — | V1022 ✓ | V1022 ✓ |
| 1023 | Enterprise Project Number15 | número |  | — | V1023 ✓ | V1023 ✓ |
| 1024 | Enterprise Project Number16 | número |  | — | V1024 ✓ | V1024 ✓ |
| 1025 | Enterprise Project Number17 | número |  | — | V1025 ✓ | V1025 ✓ |
| 1026 | Enterprise Project Number18 | número |  | — | V1026 ✓ | V1026 ✓ |
| 1027 | Enterprise Project Number19 | número |  | — | V1027 ✓ | V1027 ✓ |
| 1028 | Enterprise Project Number20 | número |  | — | V1028 ✓ | V1028 ✓ |
| 1029 | Enterprise Project Number21 | número |  | — | V1029 ✓ | V1029 ✓ |
| 1030 | Enterprise Project Number22 | número |  | — | V1030 ✓ | V1030 ✓ |
| 1031 | Enterprise Project Number23 | número |  | — | V1031 ✓ | V1031 ✓ |
| 1032 | Enterprise Project Number24 | número |  | — | V1032 ✓ | V1032 ✓ |
| 1033 | Enterprise Project Number25 | número |  | — | V1033 ✓ | V1033 ✓ |
| 1034 | Enterprise Project Number26 | número |  | — | V1034 ✓ | V1034 ✓ |
| 1035 | Enterprise Project Number27 | número |  | — | V1035 ✓ | V1035 ✓ |
| 1036 | Enterprise Project Number28 | número |  | — | V1036 ✓ | V1036 ✓ |
| 1037 | Enterprise Project Number29 | número |  | — | V1037 ✓ | V1037 ✓ |
| 1038 | Enterprise Project Number30 | número |  | — | V1038 ✓ | V1038 ✓ |
| 1039 | Enterprise Project Number31 | número |  | — | V1039 ✓ | V1039 ✓ |
| 1040 | Enterprise Project Number32 | número |  | — | V1040 ✓ | V1040 ✓ |
| 1041 | Enterprise Project Number33 | número |  | — | V1041 ✓ | V1041 ✓ |
| 1042 | Enterprise Project Number34 | número |  | — | V1042 ✓ | V1042 ✓ |
| 1043 | Enterprise Project Number35 | número |  | — | V1043 ✓ | V1043 ✓ |
| 1044 | Enterprise Project Number36 | número |  | — | V1044 ✓ | V1044 ✓ |
| 1045 | Enterprise Project Number37 | número |  | — | V1045 ✓ | V1045 ✓ |
| 1046 | Enterprise Project Number38 | número |  | — | V1046 ✓ | V1046 ✓ |
| 1047 | Enterprise Project Number39 | número |  | — | V1047 ✓ | V1047 ✓ |
| 1048 | Enterprise Project Number40 | número |  | — | V1048 ✓ | V1048 ✓ |
| 1049 | Enterprise Project Text1 | texto |  | — | V1049 ✓ | V1049 ✓ |
| 1050 | Enterprise Project Text2 | texto |  | — | V1050 ✓ | V1050 ✓ |
| 1051 | Enterprise Project Text3 | texto |  | — | V1051 ✓ | V1051 ✓ |
| 1052 | Enterprise Project Text4 | texto |  | — | V1052 ✓ | V1052 ✓ |
| 1053 | Enterprise Project Text5 | texto |  | — | V1053 ✓ | V1053 ✓ |
| 1054 | Enterprise Project Text6 | texto |  | — | V1054 ✓ | V1054 ✓ |
| 1055 | Enterprise Project Text7 | texto |  | — | V1055 ✓ | V1055 ✓ |
| 1056 | Enterprise Project Text8 | texto |  | — | V1056 ✓ | V1056 ✓ |
| 1057 | Enterprise Project Text9 | texto |  | — | V1057 ✓ | V1057 ✓ |
| 1058 | Enterprise Project Text10 | texto |  | — | V1058 ✓ | V1058 ✓ |
| 1059 | Enterprise Project Text11 | texto |  | — | V1059 ✓ | V1059 ✓ |
| 1060 | Enterprise Project Text12 | texto |  | — | V1060 ✓ | V1060 ✓ |
| 1061 | Enterprise Project Text13 | texto |  | — | V1061 ✓ | V1061 ✓ |
| 1062 | Enterprise Project Text14 | texto |  | — | V1062 ✓ | V1062 ✓ |
| 1063 | Enterprise Project Text15 | texto |  | — | V1063 ✓ | V1063 ✓ |
| 1064 | Enterprise Project Text16 | texto |  | — | V1064 ✓ | V1064 ✓ |
| 1065 | Enterprise Project Text17 | texto |  | — | V1065 ✓ | V1065 ✓ |
| 1066 | Enterprise Project Text18 | texto |  | — | V1066 ✓ | V1066 ✓ |
| 1067 | Enterprise Project Text19 | texto |  | — | V1067 ✓ | V1067 ✓ |
| 1068 | Enterprise Project Text20 | texto |  | — | V1068 ✓ | V1068 ✓ |
| 1069 | Enterprise Project Text21 | texto |  | — | V1069 ✓ | V1069 ✓ |
| 1070 | Enterprise Project Text22 | texto |  | — | V1070 ✓ | V1070 ✓ |
| 1071 | Enterprise Project Text23 | texto |  | — | V1071 ✓ | V1071 ✓ |
| 1072 | Enterprise Project Text24 | texto |  | — | V1072 ✓ | V1072 ✓ |
| 1073 | Enterprise Project Text25 | texto |  | — | V1073 ✓ | V1073 ✓ |
| 1074 | Enterprise Project Text26 | texto |  | — | V1074 ✓ | V1074 ✓ |
| 1075 | Enterprise Project Text27 | texto |  | — | V1075 ✓ | V1075 ✓ |
| 1076 | Enterprise Project Text28 | texto |  | — | V1076 ✓ | V1076 ✓ |
| 1077 | Enterprise Project Text29 | texto |  | — | V1077 ✓ | V1077 ✓ |
| 1078 | Enterprise Project Text30 | texto |  | — | V1078 ✓ | V1078 ✓ |
| 1079 | Enterprise Project Text31 | texto |  | — | V1079 ✓ | V1079 ✓ |
| 1080 | Enterprise Project Text32 | texto |  | — | V1080 ✓ | V1080 ✓ |
| 1081 | Enterprise Project Text33 | texto |  | — | V1081 ✓ | V1081 ✓ |
| 1082 | Enterprise Project Text34 | texto |  | — | V1082 ✓ | V1082 ✓ |
| 1083 | Enterprise Project Text35 | texto |  | — | V1083 ✓ | V1083 ✓ |
| 1084 | Enterprise Project Text36 | texto |  | — | V1084 ✓ | V1084 ✓ |
| 1085 | Enterprise Project Text37 | texto |  | — | V1085 ✓ | V1085 ✓ |
| 1086 | Enterprise Project Text38 | texto |  | — | V1086 ✓ | V1086 ✓ |
| 1087 | Enterprise Project Text39 | texto |  | — | V1087 ✓ | V1087 ✓ |
| 1088 | Enterprise Project Text40 | texto |  | — | V1088 ✓ | V1088 ✓ |
| 1089 | Resource Enterprise Outline Code1 | texto |  | — | — | — |
| 1090 | Resource Enterprise Outline Code2 | texto |  | — | — | — |
| 1091 | Resource Enterprise Outline Code3 | texto |  | — | — | — |
| 1092 | Resource Enterprise Outline Code4 | texto |  | — | — | — |
| 1093 | Resource Enterprise Outline Code5 | texto |  | — | — | — |
| 1094 | Resource Enterprise Outline Code6 | texto |  | — | — | — |
| 1095 | Resource Enterprise Outline Code7 | texto |  | — | — | — |
| 1096 | Resource Enterprise Outline Code8 | texto |  | — | — | — |
| 1097 | Resource Enterprise Outline Code9 | texto |  | — | — | — |
| 1098 | Resource Enterprise Outline Code10 | texto |  | — | — | — |
| 1099 | Resource Enterprise Outline Code11 | texto |  | — | — | — |
| 1100 | Resource Enterprise Outline Code12 | texto |  | — | — | — |
| 1101 | Resource Enterprise Outline Code13 | texto |  | — | — | — |
| 1102 | Resource Enterprise Outline Code14 | texto |  | — | — | — |
| 1103 | Resource Enterprise Outline Code15 | texto |  | — | — | — |
| 1104 | Resource Enterprise Outline Code16 | texto |  | — | — | — |
| 1105 | Resource Enterprise Outline Code17 | texto |  | — | — | — |
| 1106 | Resource Enterprise Outline Code18 | texto |  | — | — | — |
| 1107 | Resource Enterprise Outline Code19 | texto |  | — | — | — |
| 1108 | Resource Enterprise Outline Code20 | texto |  | — | — | — |
| 1109 | Resource Enterprise Outline Code21 | texto |  | — | — | — |
| 1110 | Resource Enterprise Outline Code22 | texto |  | — | — | — |
| 1111 | Resource Enterprise Outline Code23 | texto |  | — | — | — |
| 1112 | Resource Enterprise Outline Code24 | texto |  | — | — | — |
| 1113 | Resource Enterprise Outline Code25 | texto |  | — | — | — |
| 1114 | Resource Enterprise Outline Code26 | texto |  | — | — | — |
| 1115 | Resource Enterprise Outline Code27 | texto |  | — | — | — |
| 1116 | Resource Enterprise Outline Code28 | texto |  | — | — | — |
| 1117 | Resource Enterprise Outline Code29 | texto |  | — | — | — |
| 1118 | Resource Enterprise Rbs | texto |  | — | — | — |
| 1119 | Physical Percent Complete | porcentaje |  | — | V1119 ✓ | V1119 ✓ |
| 1120 | Request Demand | texto |  | — | — | — |
| 1121 | Status Indicator | texto |  | — | — | — |
| 1122 | Earned Value Method | método-ve |  | — | V1122 ✓ | V1122 ✓ |
| 1129 | Resource Enterprise Multi Value Code20 | texto |  | — | — | — |
| 1130 | Resource Enterprise Multi Value Code21 | texto |  | — | — | — |
| 1131 | Resource Enterprise Multi Value Code22 | texto |  | — | — | — |
| 1132 | Resource Enterprise Multi Value Code23 | texto |  | — | — | — |
| 1133 | Resource Enterprise Multi Value Code24 | texto |  | — | — | — |
| 1134 | Resource Enterprise Multi Value Code25 | texto |  | — | — | — |
| 1135 | Resource Enterprise Multi Value Code26 | texto |  | — | — | — |
| 1136 | Resource Enterprise Multi Value Code27 | texto |  | — | — | — |
| 1137 | Resource Enterprise Multi Value Code28 | texto |  | — | — | — |
| 1138 | Resource Enterprise Multi Value Code29 | texto |  | — | — | — |
| 1139 | Actual Work Protected | trabajo |  | — | V1139 ✓ | V1139 ✓ |
| 1140 | Actual Overtime Work Protected | trabajo |  | — | V1140 ✓ | V1140 ✓ |
| 1143 | GUID | guid |  | — | F1+0 ✓ | F1+0 ✓ |
| 1144 | Task Calendar GUID | guid |  | — | V1144 ✓ | V1144 ✓ |
| 1146 | Deliverable GUID | guid |  | — | V1146 ✓ | V1146 ✓ |
| 1147 | Deliverable Type | texto |  | — | V1147 ✓ | V1147 ✓ |
| 1152 | Deliverable Start | fecha-hora |  | — | V1152 ✓ | V1152 ✓ |
| 1153 | Deliverable Finish | fecha-hora |  | — | V1153 ✓ | V1153 ✓ |
| 1165 | Publish | booleano |  | — | — | — |
| 1166 | Status Manager | texto |  | — | — | — |
| 1167 | Error Message | texto |  | — | — | — |
| 1169 | Subproject GUID | guid |  | — | — | — |
| 1170 | Assignment Owner | texto |  | — | — | — |
| 1171 | Budget Work | trabajo |  | — | V1171 ✓ | V1171 ✓ |
| 1172 | Budget Cost | moneda |  | — | V1172 ✓ | V1172 ✓ |
| 1173 | Baseline Fixed Cost Accrual | acumulación |  | — | F1+44 ✓ | F1+40 ✓ |
| 1174 | Baseline Deliverable Start | fecha-hora |  | — | V1174 ✓ | V1174 ✓ |
| 1175 | Baseline Deliverable Finish | fecha-hora |  | — | V1175 ✓ | V1175 ✓ |
| 1176 | Baseline Budget Work | trabajo |  | — | V1176 ✓ | V1176 ✓ |
| 1177 | Baseline Budget Cost | moneda |  | — | V1177 ✓ | V1177 ✓ |
| 1180 | Baseline1 Fixed Cost Accrual | acumulación |  | — | V1180 ✓ | V1180 ✓ |
| 1181 | Baseline1 Deliverable Start | fecha-hora |  | — | V1181 ✓ | V1181 ✓ |
| 1182 | Baseline1 Deliverable Finish | fecha-hora |  | — | V1182 ✓ | V1182 ✓ |
| 1183 | Baseline1 Budget Work | trabajo |  | — | V1183 ✓ | V1183 ✓ |
| 1184 | Baseline1 Budget Cost | moneda |  | — | V1184 ✓ | V1184 ✓ |
| 1187 | Baseline2 Fixed Cost Accrual | acumulación |  | — | V1187 ✓ | V1187 ✓ |
| 1188 | Baseline2 Deliverable Start | fecha-hora |  | — | V1188 ✓ | V1188 ✓ |
| 1189 | Baseline2 Deliverable Finish | fecha-hora |  | — | V1189 ✓ | V1189 ✓ |
| 1190 | Baseline2 Budget Work | trabajo |  | — | V1190 ✓ | V1190 ✓ |
| 1191 | Baseline2 Budget Cost | moneda |  | — | V1191 ✓ | V1191 ✓ |
| 1194 | Baseline3 Fixed Cost Accrual | acumulación |  | — | V1194 ✓ | V1194 ✓ |
| 1195 | Baseline3 Deliverable Start | fecha-hora |  | — | V1195 ✓ | V1195 ✓ |
| 1196 | Baseline3 Deliverable Finish | fecha-hora |  | — | V1196 ✓ | V1196 ✓ |
| 1197 | Baseline3 Budget Work | trabajo |  | — | V1197 ✓ | V1197 ✓ |
| 1198 | Baseline3 Budget Cost | moneda |  | — | V1198 ✓ | V1198 ✓ |
| 1201 | Baseline4 Fixed Cost Accrual | acumulación |  | — | V1201 ✓ | V1201 ✓ |
| 1202 | Baseline4 Deliverable Start | fecha-hora |  | — | V1202 ✓ | V1202 ✓ |
| 1203 | Baseline4 Deliverable Finish | fecha-hora |  | — | V1203 ✓ | V1203 ✓ |
| 1204 | Baseline4 Budget Work | trabajo |  | — | V1204 ✓ | V1204 ✓ |
| 1205 | Baseline4 Budget Cost | moneda |  | — | V1205 ✓ | V1205 ✓ |
| 1208 | Baseline5 Fixed Cost Accrual | acumulación |  | — | V1208 ✓ | V1208 ✓ |
| 1209 | Baseline5 Deliverable Start | fecha-hora |  | — | V1209 ✓ | V1209 ✓ |
| 1210 | Baseline5 Deliverable Finish | fecha-hora |  | — | V1210 ✓ | V1210 ✓ |
| 1211 | Baseline5 Budget Work | trabajo |  | — | V1211 ✓ | V1211 ✓ |
| 1212 | Baseline5 Budget Cost | moneda |  | — | V1212 ✓ | V1212 ✓ |
| 1215 | Baseline6 Fixed Cost Accrual | acumulación |  | — | V1215 ✓ | V1215 ✓ |
| 1216 | Baseline6 Deliverable Start | fecha-hora |  | — | V1216 ✓ | V1216 ✓ |
| 1217 | Baseline6 Deliverable Finish | fecha-hora |  | — | V1217 ✓ | V1217 ✓ |
| 1218 | Baseline6 Budget Work | trabajo |  | — | V1218 ✓ | V1218 ✓ |
| 1219 | Baseline6 Budget Cost | moneda |  | — | V1219 ✓ | V1219 ✓ |
| 1222 | Baseline7 Fixed Cost Accrual | acumulación |  | — | V1222 ✓ | V1222 ✓ |
| 1223 | Baseline7 Deliverable Start | fecha-hora |  | — | V1223 ✓ | V1223 ✓ |
| 1224 | Baseline7 Deliverable Finish | fecha-hora |  | — | V1224 ✓ | V1224 ✓ |
| 1225 | Baseline7 Budget Work | trabajo |  | — | V1225 ✓ | V1225 ✓ |
| 1226 | Baseline7 Budget Cost | moneda |  | — | V1226 ✓ | V1226 ✓ |
| 1229 | Baseline8 Fixed Cost Accrual | acumulación |  | — | V1229 ✓ | V1229 ✓ |
| 1230 | Baseline8 Deliverable Start | fecha-hora |  | — | V1230 ✓ | V1230 ✓ |
| 1231 | Baseline8 Deliverable Finish | fecha-hora |  | — | V1231 ✓ | V1231 ✓ |
| 1232 | Baseline8 Budget Work | trabajo |  | — | V1232 ✓ | V1232 ✓ |
| 1233 | Baseline8 Budget Cost | moneda |  | — | V1233 ✓ | V1233 ✓ |
| 1236 | Baseline9 Fixed Cost Accrual | acumulación |  | — | V1236 ✓ | V1236 ✓ |
| 1237 | Baseline9 Deliverable Start | fecha-hora |  | — | V1237 ✓ | V1237 ✓ |
| 1238 | Baseline9 Deliverable Finish | fecha-hora |  | — | V1238 ✓ | V1238 ✓ |
| 1239 | Baseline9 Budget Work | trabajo |  | — | V1239 ✓ | V1239 ✓ |
| 1240 | Baseline9 Budget Cost | moneda |  | — | V1240 ✓ | V1240 ✓ |
| 1243 | Baseline10 Fixed Cost Accrual | acumulación |  | — | V1243 ✓ | V1243 ✓ |
| 1244 | Baseline10 Deliverable Start | fecha-hora |  | — | V1244 ✓ | V1244 ✓ |
| 1245 | Baseline10 Deliverable Finish | fecha-hora |  | — | V1245 ✓ | V1245 ✓ |
| 1246 | Baseline10 Budget Work | trabajo |  | — | V1246 ✓ | V1246 ✓ |
| 1247 | Baseline10 Budget Cost | moneda |  | — | V1247 ✓ | V1247 ✓ |
| 1250 | Recalc Outline Codes | booleano |  | — | F1+46 ✓ | F1+42 ✓ |
| 1276 | Deliverable Name | texto |  | — | V1276 ✓ | V1276 ✓ |
| 1279 | Active | booleano |  | — | — | — |
| 1280 | Task Mode | modo-tarea |  | — | — | — |
| 1281 | Placeholder | booleano |  | — | — | — |
| 1282 | Warning | booleano |  | — | — | — |
| 1283 | Start | fecha-hora |  | F0+88 | F0+88 | F1+50 ✓ |
| 1284 | Finish | fecha-hora |  | F0+92 | F0+92 | F1+54 ✓ |
| 1285 | Start Text | texto |  | — | — | V1285 ✓ |
| 1286 | Finish Text | texto |  | — | — | V1286 ✓ |
| 1287 | Duration Text | texto |  | — | — | V1287 ✓ |
| 1288 | Manual Duration | duración |  | — | — | F1+58 ✓ |
| 1289 | Manual Duration Units | unidad-tiempo |  | — | — | F1+62 ✓ |
| 1295 | Is Start Valid | booleano |  | — | — | — |
| 1296 | Is Finish Valid | booleano |  | — | — | — |
| 1297 | Is Duration Valid | booleano |  | — | — | — |
| 1299 | Baseline Start | fecha-hora |  | F0+104 | F0+104 | V1299 ✓ |
| 1300 | Baseline Finish | fecha-hora |  | F0+108 | F0+108 | V1300 ✓ |
| 1301 | Baseline Duration | duración | 179 | F0+74 | F0+74 | V1301 ✓ |
| 1302 | Baseline1 Start | fecha-hora |  | — | V482 | V1302 ✓ |
| 1303 | Baseline1 Finish | fecha-hora |  | — | V483 | V1303 ✓ |
| 1304 | Baseline1 Duration | duración |  | — | V487 | V1304 ✓ |
| 1305 | Baseline2 Start | fecha-hora |  | — | V493 | V1305 ✓ |
| 1306 | Baseline2 Finish | fecha-hora |  | — | V494 | V1306 ✓ |
| 1307 | Baseline2 Duration | duración |  | — | V498 | V1307 ✓ |
| 1308 | Baseline3 Start | fecha-hora |  | — | V504 | V1308 ✓ |
| 1309 | Baseline3 Finish | fecha-hora |  | — | V505 | V1309 ✓ |
| 1310 | Baseline3 Duration | duración |  | — | V509 | V1310 ✓ |
| 1311 | Baseline4 Start | fecha-hora |  | — | V515 | V1311 ✓ |
| 1312 | Baseline4 Finish | fecha-hora |  | — | V516 | V1312 ✓ |
| 1313 | Baseline4 Duration | duración |  | — | V520 | V1313 ✓ |
| 1314 | Baseline5 Start | fecha-hora |  | — | V526 | V1314 ✓ |
| 1315 | Baseline5 Finish | fecha-hora |  | — | V527 | V1315 ✓ |
| 1316 | Baseline5 Duration | duración |  | — | V531 | V1316 ✓ |
| 1317 | Baseline6 Start | fecha-hora |  | — | V544 | V1317 ✓ |
| 1318 | Baseline6 Finish | fecha-hora |  | — | V545 | V1318 ✓ |
| 1319 | Baseline6 Duration | duración |  | — | V549 | V1319 ✓ |
| 1320 | Baseline7 Start | fecha-hora |  | — | V555 | V1320 ✓ |
| 1321 | Baseline7 Finish | fecha-hora |  | — | V556 | V1321 ✓ |
| 1322 | Baseline7 Duration | duración |  | — | V560 | V1322 ✓ |
| 1323 | Baseline8 Start | fecha-hora |  | — | V566 | V1323 ✓ |
| 1324 | Baseline8 Finish | fecha-hora |  | — | V567 | V1324 ✓ |
| 1325 | Baseline8 Duration | duración |  | — | V571 | V1325 ✓ |
| 1326 | Baseline9 Start | fecha-hora |  | — | V577 | V1326 ✓ |
| 1327 | Baseline9 Finish | fecha-hora |  | — | V578 | V1327 ✓ |
| 1328 | Baseline9 Duration | duración |  | — | V582 | V1328 ✓ |
| 1329 | Baseline10 Start | fecha-hora |  | — | V588 | V1329 ✓ |
| 1330 | Baseline10 Finish | fecha-hora |  | — | V589 | V1330 ✓ |
| 1331 | Baseline10 Duration | duración |  | — | V593 | V1331 ✓ |
| 1332 | Ignore Warnings | booleano |  | — | — | — |
| 1335 | Peak | unidades |  | — | — | — |
| 1338 | Scheduled Start | fecha-hora |  | — | — | F0+64 |
| 1339 | Scheduled Finish | fecha-hora |  | — | — | F0+68 |
| 1340 | Scheduled Duration | duración | 181 | — | — | F0+42 |
| 1381 | Path Driving Predecessor | booleano |  | — | — | — |
| 1382 | Path Predecessor | booleano |  | — | — | — |
| 1383 | Path Driven Successor | booleano |  | — | — | — |
| 1384 | Path Successor | booleano |  | — | — | — |
| 1405 | Task Summary Name | texto |  | — | — | — |
| 1407 | Board Status | texto |  | — | — | — |
| 1408 | Show On Board | texto |  | — | — | — |
| 1409 | Sprint | texto |  | — | — | — |
| 1410 | Sprint Start | fecha-hora |  | — | — | — |
| 1411 | Sprint Finish | fecha-hora |  | — | — | — |
| 1412 | Board Status ID | entero32 |  | — | — | — |
| 1413 | Sprint ID | entero32 |  | — | — | — |

### Tareas: identificadores que cambian de significado en MPP14

En los archivos MPP14 estos ID designan otro campo que en MPP9/MPP12 (la tabla de arriba da el significado de MPP9/MPP12).

| ID | Campo en MPP14 | Tipo |
|---:|---|---|
| 27 | Baseline Estimated Duration | duración |
| 29 | Scheduled Duration | duración |
| 35 | Scheduled Start | fecha-hora |
| 36 | Scheduled Finish | fecha-hora |
| 43 | Baseline Estimated Start | fecha-hora |
| 44 | Baseline Estimated Finish | fecha-hora |
| 482 | Baseline1 Estimated Start | fecha-hora |
| 483 | Baseline1 Estimated Finish | fecha-hora |
| 487 | Baseline1 Estimated Duration | duración |
| 493 | Baseline2 Estimated Start | fecha-hora |
| 494 | Baseline2 Estimated Finish | fecha-hora |
| 498 | Baseline2 Estimated Duration | duración |
| 504 | Baseline3 Estimated Start | fecha-hora |
| 505 | Baseline3 Estimated Finish | fecha-hora |
| 509 | Baseline3 Estimated Duration | duración |
| 515 | Baseline4 Estimated Start | fecha-hora |
| 516 | Baseline4 Estimated Finish | fecha-hora |
| 520 | Baseline4 Estimated Duration | duración |
| 526 | Baseline5 Estimated Start | fecha-hora |
| 527 | Baseline5 Estimated Finish | fecha-hora |
| 531 | Baseline5 Estimated Duration | duración |
| 544 | Baseline6 Estimated Start | fecha-hora |
| 545 | Baseline6 Estimated Finish | fecha-hora |
| 549 | Baseline6 Estimated Duration | duración |
| 555 | Baseline7 Estimated Start | fecha-hora |
| 556 | Baseline7 Estimated Finish | fecha-hora |
| 560 | Baseline7 Estimated Duration | duración |
| 566 | Baseline8 Estimated Start | fecha-hora |
| 567 | Baseline8 Estimated Finish | fecha-hora |
| 571 | Baseline8 Estimated Duration | duración |
| 577 | Baseline9 Estimated Start | fecha-hora |
| 578 | Baseline9 Estimated Finish | fecha-hora |
| 582 | Baseline9 Estimated Duration | duración |
| 588 | Baseline10 Estimated Start | fecha-hora |
| 589 | Baseline10 Estimated Finish | fecha-hora |
| 593 | Baseline10 Estimated Duration | duración |

## Recursos (prefijo `0x0C40`)

| ID | Campo | Tipo | Unid. | MPP9 | MPP12 | MPP14 |
|---:|---|---|---:|---|---|---|
| 0 | ID | entero32 |  | F0+4 ✓ | F0+4 ✓ | F0+4 ✓ |
| 1 | Name | texto |  | V1 ✓ | V1 ✓ | V1 ✓ |
| 2 | Initials | texto |  | V3 ✓ | V2 ✓ | V2 ✓ |
| 3 | Group | texto |  | V4 ✓ | V3 ✓ | V3 ✓ |
| 4 | Max Units | unidades |  | F0+44 ✓ | F0+44 ✓ | F0+44 ✓ |
| 5 | Base Calendar | texto |  | — | — | — |
| 6 | Standard Rate | tasa |  | F0+28 ✓ | F0+28 ✓ | F0+28 ✓ |
| 7 | Overtime Rate | tasa |  | F0+36 ✓ | F0+36 ✓ | F0+36 ✓ |
| 8 | Text1 | texto |  | V10 ✓ | V8 ✓ | V8 ✓ |
| 9 | Text2 | texto |  | V11 ✓ | V9 ✓ | V9 ✓ |
| 10 | Code | texto |  | V5 ✓ | V10 ✓ | V10 ✓ |
| 11 | Actual Cost | moneda |  | F0+132 ✓ | F0+132 ✓ | F0+132 ✓ |
| 12 | Cost | moneda |  | F0+140 ✓ | F0+140 ✓ | F0+140 ✓ |
| 13 | Work | trabajo |  | F0+52 ✓ | F0+52 ✓ | F0+52 ✓ |
| 14 | Actual Work | trabajo |  | F0+60 ✓ | F0+60 ✓ | F0+60 ✓ |
| 15 | Baseline Work | trabajo |  | F0+68 ✓ | F0+68 ✓ | F0+68 ✓ |
| 16 | Overtime Work | trabajo |  | F0+76 ✓ | F0+76 ✓ | F0+76 ✓ |
| 17 | Baseline Cost | moneda |  | F0+148 ✓ | F0+148 ✓ | F0+148 ✓ |
| 18 | Cost Per Use | moneda |  | F0+84 ✓ | F0+84 ✓ | F0+84 ✓ |
| 19 | Accrue At | acumulación |  | F0+12 ✓ | F0+12 ✓ | F0+12 ✓ |
| 20 | Notes | notas |  | V124 ✓ | V20 ✓ | V20 ✓ |
| 21 | Remaining Cost | moneda |  | F0+156 ✓ | F0+156 ✓ | F0+156 ✓ |
| 22 | Remaining Work | trabajo |  | F0+92 ✓ | F0+92 ✓ | F0+92 ✓ |
| 23 | Work Variance | duración |  | — | — | — |
| 24 | Cost Variance | moneda |  | — | — | — |
| 25 | Overallocated | booleano |  | — | — | — |
| 26 | Peak | unidades |  | F0+124 ✓ | F0+124 ✓ | F0+124 ✓ |
| 27 | Unique ID | entero32 |  | F0+0 ✓ | F0+0 ✓ | F0+0 ✓ |
| 28 | Notes | notas |  | V124 | V20 | V20 |
| 29 | Percent Work Complete | porcentaje |  | — | — | — |
| 30 | Text3 | texto |  | V12 ✓ | V30 ✓ | V30 ✓ |
| 31 | Text4 | texto |  | V13 ✓ | V31 ✓ | V31 ✓ |
| 32 | Text5 | texto |  | V14 ✓ | V32 ✓ | V32 ✓ |
| 33 | Objects | número |  | — | — | — |
| 34 | Linked Fields | booleano |  | — | — | — |
| 35 | Email Address | texto |  | V6 ✓ | V35 ✓ | V35 ✓ |
| 38 | Regular Work | trabajo |  | F0+100 ✓ | F0+100 ✓ | F0+100 ✓ |
| 39 | Actual Overtime Work | trabajo |  | F0+108 ✓ | F0+108 ✓ | F0+108 ✓ |
| 40 | Remaining Overtime Work | trabajo |  | F0+116 ✓ | F0+116 ✓ | F0+116 ✓ |
| 47 | Overtime Cost | moneda |  | F0+164 ✓ | F0+164 ✓ | F0+164 ✓ |
| 48 | Actual Overtime Cost | moneda |  | F0+172 ✓ | F0+172 ✓ | F0+172 ✓ |
| 49 | Remaining Overtime Cost | moneda |  | F0+180 ✓ | F0+180 ✓ | F0+180 ✓ |
| 51 | BCWS | moneda |  | — | — | — |
| 52 | BCWP | moneda |  | — | — | — |
| 53 | ACWP | moneda |  | — | — | — |
| 54 | SV | moneda |  | — | — | — |
| 57 | Available From | fecha-hora |  | F0+20 ✓ | F0+20 ✓ | F0+20 ✓ |
| 58 | Available To | fecha-hora |  | F0+24 ✓ | F0+24 ✓ | F0+24 ✓ |
| 61 | Cost Rate A | binario |  | V135 ✓ | V61 ✓ | V61 ✓ |
| 62 | Cost Rate B | binario |  | V136 ✓ | V62 ✓ | V62 ✓ |
| 63 | Cost Rate C | binario |  | V137 ✓ | V63 ✓ | V63 ✓ |
| 64 | Cost Rate D | binario |  | V138 ✓ | V64 ✓ | V64 ✓ |
| 65 | Cost Rate E | binario |  | V139 ✓ | V65 ✓ | V65 ✓ |
| 70 | Standard Rate Units | unidad-tasa |  | F0+8 ✓ | F0+8 ✓ | F0+8 ✓ |
| 71 | Overtime Rate Units | unidad-tasa |  | F0+10 ✓ | F0+10 ✓ | F0+10 ✓ |
| 86 | Indicators | texto |  | — | — | — |
| 97 | Text6 | texto |  | V15 ✓ | V97 ✓ | V97 ✓ |
| 98 | Text7 | texto |  | V16 ✓ | V98 ✓ | V98 ✓ |
| 99 | Text8 | texto |  | V17 ✓ | V99 ✓ | V99 ✓ |
| 100 | Text9 | texto |  | V18 ✓ | V100 ✓ | V100 ✓ |
| 101 | Text10 | texto |  | V19 ✓ | V101 ✓ | V101 ✓ |
| 102 | Start1 | fecha-hora |  | V40 ✓ | V102 ✓ | V102 ✓ |
| 103 | Start2 | fecha-hora |  | V41 ✓ | V103 ✓ | V103 ✓ |
| 104 | Start3 | fecha-hora |  | V42 ✓ | V104 ✓ | V104 ✓ |
| 105 | Start4 | fecha-hora |  | V43 ✓ | V105 ✓ | V105 ✓ |
| 106 | Start5 | fecha-hora |  | V44 ✓ | V106 ✓ | V106 ✓ |
| 107 | Finish1 | fecha-hora |  | V50 ✓ | V107 ✓ | V107 ✓ |
| 108 | Finish2 | fecha-hora |  | V51 ✓ | V108 ✓ | V108 ✓ |
| 109 | Finish3 | fecha-hora |  | V52 ✓ | V109 ✓ | V109 ✓ |
| 110 | Finish4 | fecha-hora |  | V53 ✓ | V110 ✓ | V110 ✓ |
| 111 | Finish5 | fecha-hora |  | V54 ✓ | V111 ✓ | V111 ✓ |
| 112 | Number1 | número |  | V60 ✓ | V112 ✓ | V112 ✓ |
| 113 | Number2 | número |  | V61 ✓ | V113 ✓ | V113 ✓ |
| 114 | Number3 | número |  | V62 ✓ | V114 ✓ | V114 ✓ |
| 115 | Number4 | número |  | V63 ✓ | V115 ✓ | V115 ✓ |
| 116 | Number5 | número |  | V64 ✓ | V116 ✓ | V116 ✓ |
| 117 | Duration1 | duración | 120 | V80 ✓ | V117 ✓ | V117 ✓ |
| 118 | Duration2 | duración | 121 | V81 ✓ | V118 ✓ | V118 ✓ |
| 119 | Duration3 | duración | 122 | V82 ✓ | V119 ✓ | V119 ✓ |
| 120 | Duration1 Units | unidad-tiempo |  | V90 ✓ | V120 ✓ | V120 ✓ |
| 121 | Duration2 Units | unidad-tiempo |  | V91 ✓ | V121 ✓ | V121 ✓ |
| 122 | Duration3 Units | unidad-tiempo |  | V92 ✓ | V122 ✓ | V122 ✓ |
| 123 | Cost1 | moneda |  | V125 ✓ | V123 ✓ | V123 ✓ |
| 124 | Cost2 | moneda |  | V126 ✓ | V124 ✓ | V124 ✓ |
| 125 | Cost3 | moneda |  | V127 ✓ | V125 ✓ | V125 ✓ |
| 126 | Flag10 | booleano |  | — | — | — |
| 127 | Flag1 | booleano |  | — | — | — |
| 128 | Flag2 | booleano |  | — | — | — |
| 129 | Flag3 | booleano |  | — | — | — |
| 130 | Flag4 | booleano |  | — | — | — |
| 131 | Flag5 | booleano |  | — | — | — |
| 132 | Flag6 | booleano |  | — | — | — |
| 133 | Flag7 | booleano |  | — | — | — |
| 134 | Flag8 | booleano |  | — | — | — |
| 135 | Flag9 | booleano |  | — | — | — |
| 136 | Hyperlink Data | binario |  | V123 ✓ | V136 ✓ | V136 ✓ |
| 138 | Hyperlink | texto |  | — | — | — |
| 139 | Hyperlink Address | texto |  | — | — | — |
| 140 | Hyperlink Subaddress | texto |  | — | — | — |
| 141 | Hyperlink Href | texto |  | — | — | — |
| 144 | Assignment | booleano |  | — | — | — |
| 152 | Subproject Resource Unique ID | entero32 |  | V102 ✓ | V152 ✓ | — |
| 159 | Task Summary Name | texto |  | — | — | — |
| 163 | Can Level | booleano |  | — | — | — |
| 164 | Work Contour | perfil-trabajo |  | — | — | — |
| 166 | Cost4 | moneda |  | V128 ✓ | V166 ✓ | V166 ✓ |
| 167 | Cost5 | moneda |  | V129 ✓ | V167 ✓ | V167 ✓ |
| 168 | Cost6 | moneda |  | V130 ✓ | V168 ✓ | V168 ✓ |
| 169 | Cost7 | moneda |  | V131 ✓ | V169 ✓ | V169 ✓ |
| 170 | Cost8 | moneda |  | V132 ✓ | V170 ✓ | V170 ✓ |
| 171 | Cost9 | moneda |  | V133 ✓ | V171 ✓ | V171 ✓ |
| 172 | Cost10 | moneda |  | V134 ✓ | V172 ✓ | V172 ✓ |
| 173 | Date1 | fecha-hora |  | V103 ✓ | V173 ✓ | V173 ✓ |
| 174 | Date2 | fecha-hora |  | V104 ✓ | V174 ✓ | V174 ✓ |
| 175 | Date3 | fecha-hora |  | V105 ✓ | V175 ✓ | V175 ✓ |
| 176 | Date4 | fecha-hora |  | V106 ✓ | V176 ✓ | V176 ✓ |
| 177 | Date5 | fecha-hora |  | V107 ✓ | V177 ✓ | V177 ✓ |
| 178 | Date6 | fecha-hora |  | V108 ✓ | V178 ✓ | V178 ✓ |
| 179 | Date7 | fecha-hora |  | V109 ✓ | V179 ✓ | V179 ✓ |
| 180 | Date8 | fecha-hora |  | V110 ✓ | V180 ✓ | V180 ✓ |
| 181 | Date9 | fecha-hora |  | V111 ✓ | V181 ✓ | V181 ✓ |
| 182 | Date10 | fecha-hora |  | V112 ✓ | V182 ✓ | V182 ✓ |
| 183 | Duration4 | duración | 245 | V83 ✓ | V183 ✓ | V183 ✓ |
| 184 | Duration5 | duración | 246 | V84 ✓ | V184 ✓ | V184 ✓ |
| 185 | Duration6 | duración | 247 | V85 ✓ | V185 ✓ | V185 ✓ |
| 186 | Duration7 | duración | 248 | V86 ✓ | V186 ✓ | V186 ✓ |
| 187 | Duration8 | duración | 249 | V87 ✓ | V187 ✓ | V187 ✓ |
| 188 | Duration9 | duración | 250 | V88 ✓ | V188 ✓ | V188 ✓ |
| 189 | Duration10 | duración | 251 | V89 ✓ | V189 ✓ | V189 ✓ |
| 190 | Finish6 | fecha-hora |  | V55 ✓ | V190 ✓ | V190 ✓ |
| 191 | Finish7 | fecha-hora |  | V56 ✓ | V191 ✓ | V191 ✓ |
| 192 | Finish8 | fecha-hora |  | V57 ✓ | V192 ✓ | V192 ✓ |
| 193 | Finish9 | fecha-hora |  | V58 ✓ | V193 ✓ | V193 ✓ |
| 194 | Finish10 | fecha-hora |  | V59 ✓ | V194 ✓ | V194 ✓ |
| 195 | Flag11 | booleano |  | — | — | — |
| 196 | Flag12 | booleano |  | — | — | — |
| 197 | Flag13 | booleano |  | — | — | — |
| 198 | Flag14 | booleano |  | — | — | — |
| 199 | Flag15 | booleano |  | — | — | — |
| 200 | Flag16 | booleano |  | — | — | — |
| 201 | Flag17 | booleano |  | — | — | — |
| 202 | Flag18 | booleano |  | — | — | — |
| 203 | Flag19 | booleano |  | — | — | — |
| 204 | Flag20 | booleano |  | — | — | — |
| 205 | Number6 | número |  | V65 ✓ | V205 ✓ | V205 ✓ |
| 206 | Number7 | número |  | V66 ✓ | V206 ✓ | V206 ✓ |
| 207 | Number8 | número |  | V67 ✓ | V207 ✓ | V207 ✓ |
| 208 | Number9 | número |  | V68 ✓ | V208 ✓ | V208 ✓ |
| 209 | Number10 | número |  | V69 ✓ | V209 ✓ | V209 ✓ |
| 210 | Number11 | número |  | V70 ✓ | V210 ✓ | V210 ✓ |
| 211 | Number12 | número |  | V71 ✓ | V211 ✓ | V211 ✓ |
| 212 | Number13 | número |  | V72 ✓ | V212 ✓ | V212 ✓ |
| 213 | Number14 | número |  | V73 ✓ | V213 ✓ | V213 ✓ |
| 214 | Number15 | número |  | V74 ✓ | V214 ✓ | V214 ✓ |
| 215 | Number16 | número |  | V75 ✓ | V215 ✓ | V215 ✓ |
| 216 | Number17 | número |  | V76 ✓ | V216 ✓ | V216 ✓ |
| 217 | Number18 | número |  | V77 ✓ | V217 ✓ | V217 ✓ |
| 218 | Number19 | número |  | V78 ✓ | V218 ✓ | V218 ✓ |
| 219 | Number20 | número |  | V79 ✓ | V219 ✓ | V219 ✓ |
| 220 | Start6 | fecha-hora |  | V45 ✓ | V220 ✓ | V220 ✓ |
| 221 | Start7 | fecha-hora |  | V46 ✓ | V221 ✓ | V221 ✓ |
| 222 | Start8 | fecha-hora |  | V47 ✓ | V222 ✓ | V222 ✓ |
| 223 | Start9 | fecha-hora |  | V48 ✓ | V223 ✓ | V223 ✓ |
| 224 | Start10 | fecha-hora |  | V49 ✓ | V224 ✓ | V224 ✓ |
| 225 | Text11 | texto |  | V20 ✓ | V225 ✓ | V225 ✓ |
| 226 | Text12 | texto |  | V21 ✓ | V226 ✓ | V226 ✓ |
| 227 | Text13 | texto |  | V22 ✓ | V227 ✓ | V227 ✓ |
| 228 | Text14 | texto |  | V23 ✓ | V228 ✓ | V228 ✓ |
| 229 | Text15 | texto |  | V24 ✓ | V229 ✓ | V229 ✓ |
| 230 | Text16 | texto |  | V25 ✓ | V230 ✓ | V230 ✓ |
| 231 | Text17 | texto |  | V26 ✓ | V231 ✓ | V231 ✓ |
| 232 | Text18 | texto |  | V27 ✓ | V232 ✓ | V232 ✓ |
| 233 | Text19 | texto |  | V28 ✓ | V233 ✓ | V233 ✓ |
| 234 | Text20 | texto |  | V29 ✓ | V234 ✓ | V234 ✓ |
| 235 | Text21 | texto |  | V30 ✓ | V235 ✓ | V235 ✓ |
| 236 | Text22 | texto |  | V31 ✓ | V236 ✓ | V236 ✓ |
| 237 | Text23 | texto |  | V32 ✓ | V237 ✓ | V237 ✓ |
| 238 | Text24 | texto |  | V33 ✓ | V238 ✓ | V238 ✓ |
| 239 | Text25 | texto |  | V34 ✓ | V239 ✓ | V239 ✓ |
| 240 | Text26 | texto |  | V35 ✓ | V240 ✓ | V240 ✓ |
| 241 | Text27 | texto |  | V36 ✓ | V241 ✓ | V241 ✓ |
| 242 | Text28 | texto |  | V37 ✓ | V242 ✓ | V242 ✓ |
| 243 | Text29 | texto |  | V38 ✓ | V243 ✓ | V243 ✓ |
| 244 | Text30 | texto |  | V39 ✓ | V244 ✓ | V244 ✓ |
| 245 | Duration4 Units | unidad-tiempo |  | V93 ✓ | V245 ✓ | V245 ✓ |
| 246 | Duration5 Units | unidad-tiempo |  | V94 ✓ | V246 ✓ | V246 ✓ |
| 247 | Duration6 Units | unidad-tiempo |  | V95 ✓ | V247 ✓ | V247 ✓ |
| 248 | Duration7 Units | unidad-tiempo |  | V96 ✓ | V248 ✓ | V248 ✓ |
| 249 | Duration8 Units | unidad-tiempo |  | V97 ✓ | V249 ✓ | V249 ✓ |
| 250 | Duration9 Units | unidad-tiempo |  | V98 ✓ | V250 ✓ | V250 ✓ |
| 251 | Duration10 Units | unidad-tiempo |  | V99 ✓ | V251 ✓ | V251 ✓ |
| 252 | Phonetics | texto |  | V7 ✓ | V252 ✓ | V252 ✓ |
| 253 | Index | entero32 |  | — | — | — |
| 257 | Assignment Delay | retraso |  | — | — | — |
| 258 | Assignment Units | unidades |  | — | — | — |
| 259 | Baseline Start | fecha-hora |  | — | — | — |
| 260 | Baseline Finish | fecha-hora |  | — | — | — |
| 261 | Confirmed | booleano |  | — | — | — |
| 262 | Finish | fecha-hora |  | — | — | — |
| 263 | Leveling Delay | duración |  | — | — | — |
| 264 | Response Pending | booleano |  | — | — | — |
| 265 | Start | fecha-hora |  | — | — | — |
| 266 | Team Status Pending | booleano |  | — | — | — |
| 267 | Update Needed | booleano |  | — | — | — |
| 268 | CV | moneda |  | — | — | — |
| 269 | Cost Rate Table | entero16 |  | — | — | — |
| 270 | Actual Start | fecha-hora |  | — | — | — |
| 271 | Actual Finish | fecha-hora |  | — | — | — |
| 272 | Workgroup | grupo-trabajo |  | F0+14 ✓ | F0+14 ✓ | F0+14 ✓ |
| 273 | Project | texto |  | — | — | — |
| 276 | Availability Data | binario |  | V142 ✓ | V276 ✓ | V276 ✓ |
| 278 | Outline Code1 | texto |  | — | — | — |
| 279 | Outline Code1 Index | entero32 |  | V113 ✓ | V279 ✓ | V279 ✓ |
| 280 | Outline Code2 | texto |  | — | — | — |
| 281 | Outline Code2 Index | entero32 |  | V114 ✓ | V281 ✓ | V281 ✓ |
| 282 | Outline Code3 | texto |  | — | — | — |
| 283 | Outline Code3 Index | entero32 |  | V115 ✓ | V283 ✓ | V283 ✓ |
| 284 | Outline Code4 | texto |  | — | — | — |
| 285 | Outline Code4 Index | entero32 |  | V116 ✓ | V285 ✓ | V285 ✓ |
| 286 | Outline Code5 | texto |  | — | — | — |
| 287 | Outline Code5 Index | entero32 |  | V117 ✓ | V287 ✓ | V287 ✓ |
| 288 | Outline Code6 | texto |  | — | — | — |
| 289 | Outline Code6 Index | entero32 |  | V118 ✓ | V289 ✓ | V289 ✓ |
| 290 | Outline Code7 | texto |  | — | — | — |
| 291 | Outline Code7 Index | entero32 |  | V119 ✓ | V291 ✓ | V291 ✓ |
| 292 | Outline Code8 | texto |  | — | — | — |
| 293 | Outline Code8 Index | entero32 |  | V120 ✓ | V293 ✓ | V293 ✓ |
| 294 | Outline Code9 | texto |  | — | — | — |
| 295 | Outline Code9 Index | entero32 |  | V121 ✓ | V295 ✓ | V295 ✓ |
| 296 | Outline Code10 | texto |  | — | — | — |
| 297 | Outline Code10 Index | entero32 |  | V122 ✓ | V297 ✓ | V297 ✓ |
| 299 | Material Label | texto |  | V8 ✓ | V299 ✓ | V299 ✓ |
| 300 | Type | tipo-recurso |  | — | — | — |
| 301 | VAC | moneda |  | — | — | — |
| 306 | Group By Summary | booleano |  | — | — | — |
| 311 | Windows User Account | texto |  | V9 ✓ | V311 ✓ | V311 ✓ |
| 312 | Hyperlink Screen Tip | texto |  | — | — | — |
| 340 | WBS | texto |  | — | — | — |
| 341 | Enterprise Data | binario |  | V143 ✓ | V341 ✓ | — |
| 342 | Baseline1 Work | trabajo |  | V144 ✓ | V342 ✓ | V342 ✓ |
| 343 | Baseline1 Cost | moneda |  | V145 ✓ | V343 ✓ | V343 ✓ |
| 348 | Baseline1 Start | fecha-hora |  | — | — | — |
| 349 | Baseline1 Finish | fecha-hora |  | — | — | — |
| 352 | Baseline2 Work | trabajo |  | V148 ✓ | V352 ✓ | V352 ✓ |
| 353 | Baseline2 Cost | moneda |  | V149 ✓ | V353 ✓ | V353 ✓ |
| 358 | Baseline2 Start | fecha-hora |  | — | — | — |
| 359 | Baseline2 Finish | fecha-hora |  | — | — | — |
| 362 | Baseline3 Work | trabajo |  | V152 ✓ | V362 ✓ | V362 ✓ |
| 363 | Baseline3 Cost | moneda |  | V153 ✓ | V363 ✓ | V363 ✓ |
| 368 | Baseline3 Start | fecha-hora |  | — | — | — |
| 369 | Baseline3 Finish | fecha-hora |  | — | — | — |
| 372 | Baseline4 Work | trabajo |  | V156 ✓ | V372 ✓ | V372 ✓ |
| 373 | Baseline4 Cost | moneda |  | V157 ✓ | V373 ✓ | V373 ✓ |
| 378 | Baseline4 Start | fecha-hora |  | — | — | — |
| 379 | Baseline4 Finish | fecha-hora |  | — | — | — |
| 382 | Baseline5 Work | trabajo |  | V160 ✓ | V382 ✓ | V382 ✓ |
| 383 | Baseline5 Cost | moneda |  | V161 ✓ | V383 ✓ | V383 ✓ |
| 388 | Baseline5 Start | fecha-hora |  | — | — | — |
| 389 | Baseline5 Finish | fecha-hora |  | — | — | — |
| 392 | Baseline6 Work | trabajo |  | V164 ✓ | V392 ✓ | V392 ✓ |
| 393 | Baseline6 Cost | moneda |  | V165 ✓ | V393 ✓ | V393 ✓ |
| 398 | Baseline6 Start | fecha-hora |  | — | — | — |
| 399 | Baseline6 Finish | fecha-hora |  | — | — | — |
| 402 | Baseline7 Work | trabajo |  | V168 ✓ | V402 ✓ | V402 ✓ |
| 403 | Baseline7 Cost | moneda |  | V169 ✓ | V403 ✓ | V403 ✓ |
| 408 | Baseline7 Start | fecha-hora |  | — | — | — |
| 409 | Baseline7 Finish | fecha-hora |  | — | — | — |
| 412 | Baseline8 Work | trabajo |  | V172 ✓ | V412 ✓ | V412 ✓ |
| 413 | Baseline8 Cost | moneda |  | V173 ✓ | V413 ✓ | V413 ✓ |
| 418 | Baseline8 Start | fecha-hora |  | — | — | — |
| 419 | Baseline8 Finish | fecha-hora |  | — | — | — |
| 422 | Baseline9 Work | trabajo |  | V176 ✓ | V422 ✓ | V422 ✓ |
| 423 | Baseline9 Cost | moneda |  | V177 ✓ | V423 ✓ | V423 ✓ |
| 428 | Baseline9 Start | fecha-hora |  | — | — | — |
| 429 | Baseline9 Finish | fecha-hora |  | — | — | — |
| 432 | Baseline10 Work | trabajo |  | V180 ✓ | V432 ✓ | V432 ✓ |
| 433 | Baseline10 Cost | moneda |  | V181 ✓ | V433 ✓ | V433 ✓ |
| 438 | Baseline10 Start | fecha-hora |  | — | — | — |
| 439 | Baseline10 Finish | fecha-hora |  | — | — | — |
| 442 | Task Outline Number | texto |  | — | — | — |
| 443 | Enterprise Unique ID | entero32 |  | V185 ✓ | V443 ✓ | V443 ✓ |
| 446 | Enterprise Cost1 | moneda |  | — | V446 ✓ | V446 ✓ |
| 447 | Enterprise Cost2 | moneda |  | — | V447 ✓ | V447 ✓ |
| 448 | Enterprise Cost3 | moneda |  | — | V448 ✓ | V448 ✓ |
| 449 | Enterprise Cost4 | moneda |  | — | V449 ✓ | V449 ✓ |
| 450 | Enterprise Cost5 | moneda |  | — | V450 ✓ | V450 ✓ |
| 451 | Enterprise Cost6 | moneda |  | — | V451 ✓ | V451 ✓ |
| 452 | Enterprise Cost7 | moneda |  | — | V452 ✓ | V452 ✓ |
| 453 | Enterprise Cost8 | moneda |  | — | V453 ✓ | V453 ✓ |
| 454 | Enterprise Cost9 | moneda |  | — | V454 ✓ | V454 ✓ |
| 455 | Enterprise Cost10 | moneda |  | — | V455 ✓ | V455 ✓ |
| 456 | Enterprise Date1 | fecha-hora |  | — | V456 ✓ | V456 ✓ |
| 457 | Enterprise Date2 | fecha-hora |  | — | V457 ✓ | V457 ✓ |
| 458 | Enterprise Date3 | fecha-hora |  | — | V458 ✓ | V458 ✓ |
| 459 | Enterprise Date4 | fecha-hora |  | — | V459 ✓ | V459 ✓ |
| 460 | Enterprise Date5 | fecha-hora |  | — | V460 ✓ | V460 ✓ |
| 461 | Enterprise Date6 | fecha-hora |  | — | V461 ✓ | V461 ✓ |
| 462 | Enterprise Date7 | fecha-hora |  | — | V462 ✓ | V462 ✓ |
| 463 | Enterprise Date8 | fecha-hora |  | — | V463 ✓ | V463 ✓ |
| 464 | Enterprise Date9 | fecha-hora |  | — | V464 ✓ | V464 ✓ |
| 465 | Enterprise Date10 | fecha-hora |  | — | V465 ✓ | V465 ✓ |
| 466 | Enterprise Date11 | fecha-hora |  | — | V466 ✓ | V466 ✓ |
| 467 | Enterprise Date12 | fecha-hora |  | — | V467 ✓ | V467 ✓ |
| 468 | Enterprise Date13 | fecha-hora |  | — | V468 ✓ | V468 ✓ |
| 469 | Enterprise Date14 | fecha-hora |  | — | V469 ✓ | V469 ✓ |
| 470 | Enterprise Date15 | fecha-hora |  | — | V470 ✓ | V470 ✓ |
| 471 | Enterprise Date16 | fecha-hora |  | — | V471 ✓ | V471 ✓ |
| 472 | Enterprise Date17 | fecha-hora |  | — | V472 ✓ | V472 ✓ |
| 473 | Enterprise Date18 | fecha-hora |  | — | V473 ✓ | V473 ✓ |
| 474 | Enterprise Date19 | fecha-hora |  | — | V474 ✓ | V474 ✓ |
| 475 | Enterprise Date20 | fecha-hora |  | — | V475 ✓ | V475 ✓ |
| 476 | Enterprise Date21 | fecha-hora |  | — | V476 ✓ | V476 ✓ |
| 477 | Enterprise Date22 | fecha-hora |  | — | V477 ✓ | V477 ✓ |
| 478 | Enterprise Date23 | fecha-hora |  | — | V478 ✓ | V478 ✓ |
| 479 | Enterprise Date24 | fecha-hora |  | — | V479 ✓ | V479 ✓ |
| 480 | Enterprise Date25 | fecha-hora |  | — | V480 ✓ | V480 ✓ |
| 481 | Enterprise Date26 | fecha-hora |  | — | V481 ✓ | V481 ✓ |
| 482 | Enterprise Date27 | fecha-hora |  | — | V482 ✓ | V482 ✓ |
| 483 | Enterprise Date28 | fecha-hora |  | — | V483 ✓ | V483 ✓ |
| 484 | Enterprise Date29 | fecha-hora |  | — | V484 ✓ | V484 ✓ |
| 485 | Enterprise Date30 | fecha-hora |  | — | V485 ✓ | V485 ✓ |
| 486 | Enterprise Duration1 | duración |  | — | V486 ✓ | V486 ✓ |
| 487 | Enterprise Duration2 | duración |  | — | V487 ✓ | V487 ✓ |
| 488 | Enterprise Duration3 | duración |  | — | V488 ✓ | V488 ✓ |
| 489 | Enterprise Duration4 | duración |  | — | V489 ✓ | V489 ✓ |
| 490 | Enterprise Duration5 | duración |  | — | V490 ✓ | V490 ✓ |
| 491 | Enterprise Duration6 | duración |  | — | V491 ✓ | V491 ✓ |
| 492 | Enterprise Duration7 | duración |  | — | V492 ✓ | V492 ✓ |
| 493 | Enterprise Duration8 | duración |  | — | V493 ✓ | V493 ✓ |
| 494 | Enterprise Duration9 | duración |  | — | V494 ✓ | V494 ✓ |
| 495 | Enterprise Duration10 | duración |  | — | V495 ✓ | V495 ✓ |
| 496 | Enterprise Duration1 Units | unidad-tiempo |  | — | V496 ✓ | V496 ✓ |
| 497 | Enterprise Duration2 Units | unidad-tiempo |  | — | V497 ✓ | V497 ✓ |
| 498 | Enterprise Duration3 Units | unidad-tiempo |  | — | V498 ✓ | V498 ✓ |
| 499 | Enterprise Duration4 Units | unidad-tiempo |  | — | V499 ✓ | V499 ✓ |
| 500 | Enterprise Duration5 Units | unidad-tiempo |  | — | V500 ✓ | V500 ✓ |
| 501 | Enterprise Duration6 Units | unidad-tiempo |  | — | V501 ✓ | V501 ✓ |
| 502 | Enterprise Duration7 Units | unidad-tiempo |  | — | V502 ✓ | V502 ✓ |
| 503 | Enterprise Duration8 Units | unidad-tiempo |  | — | V503 ✓ | V503 ✓ |
| 504 | Enterprise Duration9 Units | unidad-tiempo |  | — | V504 ✓ | V504 ✓ |
| 505 | Enterprise Duration10 Units | unidad-tiempo |  | — | V505 ✓ | V505 ✓ |
| 506 | Enterprise Flag1 | booleano |  | — | — | — |
| 507 | Enterprise Flag2 | booleano |  | — | — | — |
| 508 | Enterprise Flag3 | booleano |  | — | — | — |
| 509 | Enterprise Flag4 | booleano |  | — | — | — |
| 510 | Enterprise Flag5 | booleano |  | — | — | — |
| 511 | Enterprise Flag6 | booleano |  | — | — | — |
| 512 | Enterprise Flag7 | booleano |  | — | — | — |
| 513 | Enterprise Flag8 | booleano |  | — | — | — |
| 514 | Enterprise Flag9 | booleano |  | — | — | — |
| 515 | Enterprise Flag10 | booleano |  | — | — | — |
| 516 | Enterprise Flag11 | booleano |  | — | — | — |
| 517 | Enterprise Flag12 | booleano |  | — | — | — |
| 518 | Enterprise Flag13 | booleano |  | — | — | — |
| 519 | Enterprise Flag14 | booleano |  | — | — | — |
| 520 | Enterprise Flag15 | booleano |  | — | — | — |
| 521 | Enterprise Flag16 | booleano |  | — | — | — |
| 522 | Enterprise Flag17 | booleano |  | — | — | — |
| 523 | Enterprise Flag18 | booleano |  | — | — | — |
| 524 | Enterprise Flag19 | booleano |  | — | — | — |
| 525 | Enterprise Flag20 | booleano |  | — | — | — |
| 546 | Enterprise Number1 | número |  | — | V546 ✓ | V546 ✓ |
| 547 | Enterprise Number2 | número |  | — | V547 ✓ | V547 ✓ |
| 548 | Enterprise Number3 | número |  | — | V548 ✓ | V548 ✓ |
| 549 | Enterprise Number4 | número |  | — | V549 ✓ | V549 ✓ |
| 550 | Enterprise Number5 | número |  | — | V550 ✓ | V550 ✓ |
| 551 | Enterprise Number6 | número |  | — | V551 ✓ | V551 ✓ |
| 552 | Enterprise Number7 | número |  | — | V552 ✓ | V552 ✓ |
| 553 | Enterprise Number8 | número |  | — | V553 ✓ | V553 ✓ |
| 554 | Enterprise Number9 | número |  | — | V554 ✓ | V554 ✓ |
| 555 | Enterprise Number10 | número |  | — | V555 ✓ | V555 ✓ |
| 556 | Enterprise Number11 | número |  | — | V556 ✓ | V556 ✓ |
| 557 | Enterprise Number12 | número |  | — | V557 ✓ | V557 ✓ |
| 558 | Enterprise Number13 | número |  | — | V558 ✓ | V558 ✓ |
| 559 | Enterprise Number14 | número |  | — | V559 ✓ | V559 ✓ |
| 560 | Enterprise Number15 | número |  | — | V560 ✓ | V560 ✓ |
| 561 | Enterprise Number16 | número |  | — | V561 ✓ | V561 ✓ |
| 562 | Enterprise Number17 | número |  | — | V562 ✓ | V562 ✓ |
| 563 | Enterprise Number18 | número |  | — | V563 ✓ | V563 ✓ |
| 564 | Enterprise Number19 | número |  | — | V564 ✓ | V564 ✓ |
| 565 | Enterprise Number20 | número |  | — | V565 ✓ | V565 ✓ |
| 566 | Enterprise Number21 | número |  | — | V566 ✓ | V566 ✓ |
| 567 | Enterprise Number22 | número |  | — | V567 ✓ | V567 ✓ |
| 568 | Enterprise Number23 | número |  | — | V568 ✓ | V568 ✓ |
| 569 | Enterprise Number24 | número |  | — | V569 ✓ | V569 ✓ |
| 570 | Enterprise Number25 | número |  | — | V570 ✓ | V570 ✓ |
| 571 | Enterprise Number26 | número |  | — | V571 ✓ | V571 ✓ |
| 572 | Enterprise Number27 | número |  | — | V572 ✓ | V572 ✓ |
| 573 | Enterprise Number28 | número |  | — | V573 ✓ | V573 ✓ |
| 574 | Enterprise Number29 | número |  | — | V574 ✓ | V574 ✓ |
| 575 | Enterprise Number30 | número |  | — | V575 ✓ | V575 ✓ |
| 576 | Enterprise Number31 | número |  | — | V576 ✓ | V576 ✓ |
| 577 | Enterprise Number32 | número |  | — | V577 ✓ | V577 ✓ |
| 578 | Enterprise Number33 | número |  | — | V578 ✓ | V578 ✓ |
| 579 | Enterprise Number34 | número |  | — | V579 ✓ | V579 ✓ |
| 580 | Enterprise Number35 | número |  | — | V580 ✓ | V580 ✓ |
| 581 | Enterprise Number36 | número |  | — | V581 ✓ | V581 ✓ |
| 582 | Enterprise Number37 | número |  | — | V582 ✓ | V582 ✓ |
| 583 | Enterprise Number38 | número |  | — | V583 ✓ | V583 ✓ |
| 584 | Enterprise Number39 | número |  | — | V584 ✓ | V584 ✓ |
| 585 | Enterprise Number40 | número |  | — | V585 ✓ | V585 ✓ |
| 586 | Enterprise Outline Code1 | texto |  | — | — | — |
| 588 | Enterprise Outline Code2 | texto |  | — | — | — |
| 590 | Enterprise Outline Code3 | texto |  | — | — | — |
| 592 | Enterprise Outline Code4 | texto |  | — | — | — |
| 594 | Enterprise Outline Code5 | texto |  | — | — | — |
| 596 | Enterprise Outline Code6 | texto |  | — | — | — |
| 598 | Enterprise Outline Code7 | texto |  | — | — | — |
| 600 | Enterprise Outline Code8 | texto |  | — | — | — |
| 602 | Enterprise Outline Code9 | texto |  | — | — | — |
| 604 | Enterprise Outline Code10 | texto |  | — | — | — |
| 606 | Enterprise Outline Code11 | texto |  | — | — | — |
| 608 | Enterprise Outline Code12 | texto |  | — | — | — |
| 610 | Enterprise Outline Code13 | texto |  | — | — | — |
| 612 | Enterprise Outline Code14 | texto |  | — | — | — |
| 614 | Enterprise Outline Code15 | texto |  | — | — | — |
| 616 | Enterprise Outline Code16 | texto |  | — | — | — |
| 618 | Enterprise Outline Code17 | texto |  | — | — | — |
| 620 | Enterprise Outline Code18 | texto |  | — | — | — |
| 622 | Enterprise Outline Code19 | texto |  | — | — | — |
| 624 | Enterprise Outline Code20 | texto |  | — | — | — |
| 626 | Enterprise Outline Code21 | texto |  | — | — | — |
| 628 | Enterprise Outline Code22 | texto |  | — | — | — |
| 630 | Enterprise Outline Code23 | texto |  | — | — | — |
| 632 | Enterprise Outline Code24 | texto |  | — | — | — |
| 634 | Enterprise Outline Code25 | texto |  | — | — | — |
| 636 | Enterprise Outline Code26 | texto |  | — | — | — |
| 638 | Enterprise Outline Code27 | texto |  | — | — | — |
| 640 | Enterprise Outline Code28 | texto |  | — | — | — |
| 642 | Enterprise Outline Code29 | texto |  | — | — | — |
| 644 | Enterprise Rbs | texto |  | — | — | — |
| 646 | Enterprise Text1 | texto |  | — | V646 ✓ | V646 ✓ |
| 647 | Enterprise Text2 | texto |  | — | V647 ✓ | V647 ✓ |
| 648 | Enterprise Text3 | texto |  | — | V648 ✓ | V648 ✓ |
| 649 | Enterprise Text4 | texto |  | — | V649 ✓ | V649 ✓ |
| 650 | Enterprise Text5 | texto |  | — | V650 ✓ | V650 ✓ |
| 651 | Enterprise Text6 | texto |  | — | V651 ✓ | V651 ✓ |
| 652 | Enterprise Text7 | texto |  | — | V652 ✓ | V652 ✓ |
| 653 | Enterprise Text8 | texto |  | — | V653 ✓ | V653 ✓ |
| 654 | Enterprise Text9 | texto |  | — | V654 ✓ | V654 ✓ |
| 655 | Enterprise Text10 | texto |  | — | V655 ✓ | V655 ✓ |
| 656 | Enterprise Text11 | texto |  | — | V656 ✓ | V656 ✓ |
| 657 | Enterprise Text12 | texto |  | — | V657 ✓ | V657 ✓ |
| 658 | Enterprise Text13 | texto |  | — | V658 ✓ | V658 ✓ |
| 659 | Enterprise Text14 | texto |  | — | V659 ✓ | V659 ✓ |
| 660 | Enterprise Text15 | texto |  | — | V660 ✓ | V660 ✓ |
| 661 | Enterprise Text16 | texto |  | — | V661 ✓ | V661 ✓ |
| 662 | Enterprise Text17 | texto |  | — | V662 ✓ | V662 ✓ |
| 663 | Enterprise Text18 | texto |  | — | V663 ✓ | V663 ✓ |
| 664 | Enterprise Text19 | texto |  | — | V664 ✓ | V664 ✓ |
| 665 | Enterprise Text20 | texto |  | — | V665 ✓ | V665 ✓ |
| 666 | Enterprise Text21 | texto |  | — | V666 ✓ | V666 ✓ |
| 667 | Enterprise Text22 | texto |  | — | V667 ✓ | V667 ✓ |
| 668 | Enterprise Text23 | texto |  | — | V668 ✓ | V668 ✓ |
| 669 | Enterprise Text24 | texto |  | — | V669 ✓ | V669 ✓ |
| 670 | Enterprise Text25 | texto |  | — | V670 ✓ | V670 ✓ |
| 671 | Enterprise Text26 | texto |  | — | V671 ✓ | V671 ✓ |
| 672 | Enterprise Text27 | texto |  | — | V672 ✓ | V672 ✓ |
| 673 | Enterprise Text28 | texto |  | — | V673 ✓ | V673 ✓ |
| 674 | Enterprise Text29 | texto |  | — | V674 ✓ | V674 ✓ |
| 675 | Enterprise Text30 | texto |  | — | V675 ✓ | V675 ✓ |
| 676 | Enterprise Text31 | texto |  | — | V676 ✓ | V676 ✓ |
| 677 | Enterprise Text32 | texto |  | — | V677 ✓ | V677 ✓ |
| 678 | Enterprise Text33 | texto |  | — | V678 ✓ | V678 ✓ |
| 679 | Enterprise Text34 | texto |  | — | V679 ✓ | V679 ✓ |
| 680 | Enterprise Text35 | texto |  | — | V680 ✓ | V680 ✓ |
| 681 | Enterprise Text36 | texto |  | — | V681 ✓ | V681 ✓ |
| 682 | Enterprise Text37 | texto |  | — | V682 ✓ | V682 ✓ |
| 683 | Enterprise Text38 | texto |  | — | V683 ✓ | V683 ✓ |
| 684 | Enterprise Text39 | texto |  | — | V684 ✓ | V684 ✓ |
| 685 | Enterprise Text40 | texto |  | — | V685 ✓ | V685 ✓ |
| 686 | Generic | booleano |  | — | — | — |
| 687 | Enterprise Base Calendar | booleano |  | — | — | — |
| 688 | Enterprise Required Values | booleano |  | — | — | — |
| 689 | Enterprise Name Used | texto |  | — | — | — |
| 690 | Request Demand | texto |  | — | — | — |
| 691 | Enterprise | booleano |  | — | — | — |
| 692 | Enterprise Is Checked Out | booleano |  | — | — | — |
| 693 | Enterprise Checked Out By | texto |  | — | — | — |
| 694 | Enterprise Last Modified Date | fecha-hora |  | — | — | — |
| 695 | Enterprise Team Member | booleano |  | — | — | — |
| 696 | Inactive | booleano |  | — | — | — |
| 699 | Booking Type | tipo-reserva |  | — | V699 ✓ | V699 ✓ |
| 700 | Enterprise Multi Value20 | texto |  | — | — | — |
| 702 | Enterprise Multi Value21 | texto |  | — | — | — |
| 704 | Enterprise Multi Value22 | texto |  | — | — | — |
| 706 | Enterprise Multi Value23 | texto |  | — | — | — |
| 708 | Enterprise Multi Value24 | texto |  | — | — | — |
| 710 | Enterprise Multi Value25 | texto |  | — | — | — |
| 712 | Enterprise Multi Value26 | texto |  | — | — | — |
| 714 | Enterprise Multi Value27 | texto |  | — | — | — |
| 716 | Enterprise Multi Value28 | texto |  | — | — | — |
| 718 | Enterprise Multi Value29 | texto |  | — | — | — |
| 720 | Actual Work Protected | trabajo |  | — | V720 ✓ | V720 ✓ |
| 721 | Actual Overtime Work Protected | trabajo |  | — | V721 ✓ | V721 ✓ |
| 726 | Created | fecha-hora |  | — | — | V726 ✓ |
| 728 | GUID | guid |  | — | F1+0 ✓ | F1+0 ✓ |
| 729 | Calendar GUID | guid |  | — | F1+24 ✓ | F1+24 ✓ |
| 737 | Summary | texto |  | — | — | — |
| 738 | Error Message | texto |  | — | — | — |
| 740 | Default Assignment Owner | texto |  | — | — | — |
| 752 | Budget | booleano |  | — | — | — |
| 753 | Budget Work | trabajo |  | — | V753 ✓ | V753 ✓ |
| 754 | Budget Cost | moneda |  | — | V754 ✓ | V754 ✓ |
| 755 | Import | booleano |  | — | — | — |
| 756 | Baseline Budget Work | trabajo |  | — | V756 ✓ | V756 ✓ |
| 757 | Baseline Budget Cost | moneda |  | — | V757 ✓ | V757 ✓ |
| 760 | Baseline1 Budget Work | trabajo |  | — | V760 ✓ | V760 ✓ |
| 761 | Baseline1 Budget Cost | moneda |  | — | V761 ✓ | V761 ✓ |
| 764 | Baseline2 Budget Work | trabajo |  | — | V764 ✓ | V764 ✓ |
| 765 | Baseline2 Budget Cost | moneda |  | — | V765 ✓ | V765 ✓ |
| 768 | Baseline3 Budget Work | trabajo |  | — | V768 ✓ | V768 ✓ |
| 769 | Baseline3 Budget Cost | moneda |  | — | V769 ✓ | V769 ✓ |
| 772 | Baseline4 Budget Work | trabajo |  | — | V772 ✓ | V772 ✓ |
| 773 | Baseline4 Budget Cost | moneda |  | — | V773 ✓ | V773 ✓ |
| 776 | Baseline5 Budget Work | trabajo |  | — | V776 ✓ | V776 ✓ |
| 777 | Baseline5 Budget Cost | moneda |  | — | V777 ✓ | V777 ✓ |
| 780 | Baseline6 Budget Work | trabajo |  | — | V780 ✓ | V780 ✓ |
| 781 | Baseline6 Budget Cost | moneda |  | — | V781 ✓ | V781 ✓ |
| 784 | Baseline7 Budget Work | trabajo |  | — | V784 ✓ | V784 ✓ |
| 785 | Baseline7 Budget Cost | moneda |  | — | V785 ✓ | V785 ✓ |
| 788 | Baseline8 Budget Work | trabajo |  | — | V788 ✓ | V788 ✓ |
| 789 | Baseline8 Budget Cost | moneda |  | — | V789 ✓ | V789 ✓ |
| 792 | Baseline9 Budget Work | trabajo |  | — | V792 ✓ | V792 ✓ |
| 793 | Baseline9 Budget Cost | moneda |  | — | V793 ✓ | V793 ✓ |
| 796 | Baseline10 Budget Work | trabajo |  | — | V796 ✓ | V796 ✓ |
| 797 | Baseline10 Budget Cost | moneda |  | — | V797 ✓ | V797 ✓ |
| 800 | Team Assignment Pool | booleano |  | — | — | — |
| 801 | Cost Center | texto |  | — | V801 ✓ | V801 ✓ |
| 803 | Assignment Owner | texto |  | — | — | — |
| 808 | Active | booleano |  | — | — | — |
| 853 | Proposed Start | fecha-hora |  | — | — | — |
| 856 | Proposed Finish | fecha-hora |  | — | — | — |
| 859 | Proposed Max Units | unidades |  | — | — | — |
| 862 | Engagement Status | texto |  | — | — | — |

## Asignaciones (prefijo `0x0F40`)

| ID | Campo | Tipo | Unid. | MPP9 | MPP12 | MPP14 |
|---:|---|---|---:|---|---|---|
| 0 | Unique ID | entero32 |  | F0+0 ✓ | F0+0 ✓ | F0+0 ✓ |
| 1 | Task Unique ID | entero32 |  | F0+4 ✓ | F0+4 ✓ | F0+4 ✓ |
| 2 | Resource Unique ID | entero32 |  | F0+8 ✓ | F0+8 ✓ | F0+8 ✓ |
| 3 | Task ID | entero32 |  | — | — | — |
| 4 | Resource ID | entero32 |  | — | — | — |
| 5 | Task Name | texto |  | — | — | — |
| 6 | Resource Name | texto |  | — | — | — |
| 7 | Assignment Units | unidades |  | F0+54 ✓ | F0+54 ✓ | F0+46 ✓ |
| 8 | Work | trabajo |  | F0+62 ✓ | F0+62 ✓ | F0+54 ✓ |
| 9 | Overtime Work | trabajo |  | V1 ✓ | V9 ✓ | V9 ✓ |
| 10 | Actual Work | trabajo |  | F0+70 ✓ | F0+70 ✓ | F0+62 ✓ |
| 11 | Regular Work | trabajo |  | F0+78 ✓ | F0+78 ✓ | F0+70 ✓ |
| 12 | Remaining Work | trabajo |  | F0+86 ✓ | F0+86 ✓ | F0+78 ✓ |
| 13 | Actual Overtime Work | trabajo |  | V2 ✓ | V13 ✓ | V13 ✓ |
| 14 | Remaining Overtime Work | trabajo |  | V3 ✓ | V14 ✓ | V14 ✓ |
| 16 | Baseline Work | trabajo |  | F0+94 ✓ | F0+94 ✓ | V16 ✓ |
| 19 | Peak | unidades |  | — | — | — |
| 20 | Start | fecha-hora |  | F0+12 ✓ | F0+12 ✓ | F0+12 ✓ |
| 21 | Finish | fecha-hora |  | F0+16 ✓ | F0+16 ✓ | F0+16 ✓ |
| 22 | Actual Start | fecha-hora |  | — | — | — |
| 23 | Actual Finish | fecha-hora |  | — | — | — |
| 24 | Resume | fecha-hora |  | — | — | — |
| 25 | Assignment Delay | retraso |  | F0+24 ✓ | F0+24 ✓ | — |
| 26 | Cost | moneda |  | F0+102 ✓ | F0+102 ✓ | F0+86 ✓ |
| 27 | Overtime Cost | moneda |  | — | — | — |
| 28 | Actual Cost | moneda |  | F0+110 ✓ | F0+110 ✓ | F0+94 ✓ |
| 29 | Remaining Cost | moneda |  | F0+118 ✓ | F0+118 ✓ | F0+102 ✓ |
| 30 | Actual Overtime Cost | moneda |  | V4 ✓ | V30 ✓ | V30 ✓ |
| 31 | Remaining Overtime Cost | moneda |  | V5 ✓ | V31 ✓ | V31 ✓ |
| 32 | Baseline Cost | moneda |  | F0+126 ✓ | F0+126 ✓ | V32 ✓ |
| 34 | BCWS | moneda |  | — | — | — |
| 35 | BCWP | moneda |  | — | — | — |
| 36 | ACWP | moneda |  | — | — | — |
| 37 | SV | moneda |  | — | — | — |
| 38 | Cost Variance | moneda |  | — | — | — |
| 39 | Work Contour | perfil-trabajo |  | — | — | — |
| 43 | Percent Work Complete | porcentaje |  | — | — | — |
| 44 | Project | texto |  | — | — | — |
| 49 | Raw Timephased Remaining Regular Work | timephased_work_list |  | V7 ✓ | V49 ✓ | V49 ✓ |
| 50 | Raw Timephased Actual Regular Work | timephased_work_list |  | V9 ✓ | V50 ✓ | V50 ✓ |
| 51 | Raw Timephased Actual Overtime Work | timephased_work_list |  | — | — | — |
| 52 | Raw Timephased Baseline Work | timephased_work_list |  | — | — | — |
| 53 | Raw Timephased Baseline Cost | timephased_cost_list |  | — | — | — |
| 55 | Leveling Delay Units | unidad-tiempo |  | F0+28 ✓ | F0+28 ✓ | F0+28 ✓ |
| 71 | Notes | notas |  | V6 ✓ | V71 ✓ | V71 ✓ |
| 72 | Confirmed | booleano |  | — | — | — |
| 73 | Response Pending | booleano |  | — | — | — |
| 74 | Update Needed | booleano |  | — | — | — |
| 75 | Team Status Pending | booleano |  | — | — | — |
| 80 | Cost Rate Table | entero16 |  | F0+34 ✓ | F0+34 ✓ | F0+34 ✓ |
| 87 | Timephased Additional Working Hours | timephased_work_list |  | — | — | — |
| 88 | Text1 | texto |  | V15 ✓ | V88 ✓ | V88 ✓ |
| 89 | Text2 | texto |  | V16 ✓ | V89 ✓ | V89 ✓ |
| 90 | Text3 | texto |  | V17 ✓ | V90 ✓ | V90 ✓ |
| 91 | Text4 | texto |  | V18 ✓ | V91 ✓ | V91 ✓ |
| 92 | Text5 | texto |  | V19 ✓ | V92 ✓ | V92 ✓ |
| 93 | Text6 | texto |  | V20 ✓ | V93 ✓ | V93 ✓ |
| 94 | Text7 | texto |  | V21 ✓ | V94 ✓ | V94 ✓ |
| 95 | Text8 | texto |  | V22 ✓ | V95 ✓ | V95 ✓ |
| 96 | Text9 | texto |  | V23 ✓ | V96 ✓ | V96 ✓ |
| 97 | Text10 | texto |  | V24 ✓ | V97 ✓ | V97 ✓ |
| 98 | Start1 | fecha-hora |  | V45 ✓ | V98 ✓ | V98 ✓ |
| 99 | Start2 | fecha-hora |  | V46 ✓ | V99 ✓ | V99 ✓ |
| 100 | Start3 | fecha-hora |  | V47 ✓ | V100 ✓ | V100 ✓ |
| 101 | Start4 | fecha-hora |  | V48 ✓ | V101 ✓ | V101 ✓ |
| 102 | Start5 | fecha-hora |  | V49 ✓ | V102 ✓ | V102 ✓ |
| 103 | Finish1 | fecha-hora |  | V55 ✓ | V103 ✓ | V103 ✓ |
| 104 | Finish2 | fecha-hora |  | V56 ✓ | V104 ✓ | V104 ✓ |
| 105 | Finish3 | fecha-hora |  | V57 ✓ | V105 ✓ | V105 ✓ |
| 106 | Finish4 | fecha-hora |  | V58 ✓ | V106 ✓ | V106 ✓ |
| 107 | Finish5 | fecha-hora |  | V59 ✓ | V107 ✓ | V107 ✓ |
| 108 | Number1 | número |  | V65 ✓ | V108 ✓ | V108 ✓ |
| 109 | Number2 | número |  | V66 ✓ | V109 ✓ | V109 ✓ |
| 110 | Number3 | número |  | V67 ✓ | V110 ✓ | V110 ✓ |
| 111 | Number4 | número |  | V68 ✓ | V111 ✓ | V111 ✓ |
| 112 | Number5 | número |  | V69 ✓ | V112 ✓ | V112 ✓ |
| 113 | Duration1 | duración |  | V85 ✓ | V113 ✓ | V113 ✓ |
| 114 | Duration2 | duración |  | V86 ✓ | V114 ✓ | V114 ✓ |
| 115 | Duration3 | duración |  | V87 ✓ | V115 ✓ | V115 ✓ |
| 116 | Duration1 Units | unidad-tiempo |  | — | — | — |
| 117 | Duration2 Units | unidad-tiempo |  | — | — | — |
| 118 | Duration3 Units | unidad-tiempo |  | — | — | — |
| 119 | Cost1 | moneda |  | V128 ✓ | V119 ✓ | V119 ✓ |
| 120 | Cost2 | moneda |  | V129 ✓ | V120 ✓ | V120 ✓ |
| 121 | Cost3 | moneda |  | V130 ✓ | V121 ✓ | V121 ✓ |
| 122 | Flag10 | booleano |  | — | — | — |
| 123 | Flag1 | booleano |  | — | — | — |
| 124 | Flag2 | booleano |  | — | — | — |
| 125 | Flag3 | booleano |  | — | — | — |
| 126 | Flag4 | booleano |  | — | — | — |
| 127 | Flag5 | booleano |  | — | — | — |
| 128 | Flag6 | booleano |  | — | — | — |
| 129 | Flag7 | booleano |  | — | — | — |
| 130 | Flag8 | booleano |  | — | — | — |
| 131 | Flag9 | booleano |  | — | — | — |
| 132 | Linked Fields | booleano |  | — | — | — |
| 135 | Overallocated | booleano |  | — | — | — |
| 142 | Task Summary Name | texto |  | — | — | — |
| 144 | Raw Timephased Actual Cost | timephased_cost_list |  | — | — | — |
| 145 | Leveling Delay | duración |  | F0+30 ✓ | F0+30 ✓ | F0+30 ✓ |
| 146 | Baseline Start | fecha-hora |  | F0+36 ✓ | F0+36 ✓ | V146 ✓ |
| 147 | Baseline Finish | fecha-hora |  | F0+40 ✓ | F0+40 ✓ | V147 ✓ |
| 150 | Hyperlink Data | binario |  | — | — | — |
| 152 | Hyperlink | texto |  | — | — | — |
| 153 | Hyperlink Address | texto |  | — | — | — |
| 154 | Hyperlink Subaddress | texto |  | — | — | — |
| 155 | Hyperlink Href | texto |  | — | — | — |
| 159 | Cost4 | moneda |  | V131 ✓ | V159 ✓ | V159 ✓ |
| 160 | Cost5 | moneda |  | V132 ✓ | V160 ✓ | V160 ✓ |
| 161 | Cost6 | moneda |  | V133 ✓ | V161 ✓ | V161 ✓ |
| 162 | Cost7 | moneda |  | V134 ✓ | V162 ✓ | V162 ✓ |
| 163 | Cost8 | moneda |  | V135 ✓ | V163 ✓ | V163 ✓ |
| 164 | Cost9 | moneda |  | V136 ✓ | V164 ✓ | V164 ✓ |
| 165 | Cost10 | moneda |  | V137 ✓ | V165 ✓ | V165 ✓ |
| 166 | Date1 | fecha-hora |  | V108 ✓ | V166 ✓ | V166 ✓ |
| 167 | Date2 | fecha-hora |  | V109 ✓ | V167 ✓ | V167 ✓ |
| 168 | Date3 | fecha-hora |  | V110 ✓ | V168 ✓ | V168 ✓ |
| 169 | Date4 | fecha-hora |  | V111 ✓ | V169 ✓ | V169 ✓ |
| 170 | Date5 | fecha-hora |  | V112 ✓ | V170 ✓ | V170 ✓ |
| 171 | Date6 | fecha-hora |  | V113 ✓ | V171 ✓ | V171 ✓ |
| 172 | Date7 | fecha-hora |  | V114 ✓ | V172 ✓ | V172 ✓ |
| 173 | Date8 | fecha-hora |  | V115 ✓ | V173 ✓ | V173 ✓ |
| 174 | Date9 | fecha-hora |  | V116 ✓ | V174 ✓ | V174 ✓ |
| 175 | Date10 | fecha-hora |  | V117 ✓ | V175 ✓ | V175 ✓ |
| 176 | Duration4 | duración |  | V88 ✓ | V176 ✓ | V176 ✓ |
| 177 | Duration5 | duración |  | V89 ✓ | V177 ✓ | V177 ✓ |
| 178 | Duration6 | duración |  | V90 ✓ | V178 ✓ | V178 ✓ |
| 179 | Duration7 | duración |  | V91 ✓ | V179 ✓ | V179 ✓ |
| 180 | Duration8 | duración |  | V92 ✓ | V180 ✓ | V180 ✓ |
| 181 | Duration9 | duración |  | V93 ✓ | V181 ✓ | V181 ✓ |
| 182 | Duration10 | duración |  | V94 ✓ | V182 ✓ | V182 ✓ |
| 183 | Finish6 | fecha-hora |  | V60 ✓ | V183 ✓ | V183 ✓ |
| 184 | Finish7 | fecha-hora |  | V61 ✓ | V184 ✓ | V184 ✓ |
| 185 | Finish8 | fecha-hora |  | V62 ✓ | V185 ✓ | V185 ✓ |
| 186 | Finish9 | fecha-hora |  | V63 ✓ | V186 ✓ | V186 ✓ |
| 187 | Finish10 | fecha-hora |  | V64 ✓ | V187 ✓ | V187 ✓ |
| 188 | Flag11 | booleano |  | — | — | — |
| 189 | Flag12 | booleano |  | — | — | — |
| 190 | Flag13 | booleano |  | — | — | — |
| 191 | Flag14 | booleano |  | — | — | — |
| 192 | Flag15 | booleano |  | — | — | — |
| 193 | Flag16 | booleano |  | — | — | — |
| 194 | Flag17 | booleano |  | — | — | — |
| 195 | Flag18 | booleano |  | — | — | — |
| 196 | Flag19 | booleano |  | — | — | — |
| 197 | Flag20 | booleano |  | — | — | — |
| 198 | Number6 | número |  | V70 ✓ | V198 ✓ | V198 ✓ |
| 199 | Number7 | número |  | V71 ✓ | V199 ✓ | V199 ✓ |
| 200 | Number8 | número |  | V72 ✓ | V200 ✓ | V200 ✓ |
| 201 | Number9 | número |  | V73 ✓ | V201 ✓ | V201 ✓ |
| 202 | Number10 | número |  | V74 ✓ | V202 ✓ | V202 ✓ |
| 203 | Number11 | número |  | V75 ✓ | V203 ✓ | V203 ✓ |
| 204 | Number12 | número |  | V76 ✓ | V204 ✓ | V204 ✓ |
| 205 | Number13 | número |  | V77 ✓ | V205 ✓ | V205 ✓ |
| 206 | Number14 | número |  | V78 ✓ | V206 ✓ | V206 ✓ |
| 207 | Number15 | número |  | V79 ✓ | V207 ✓ | V207 ✓ |
| 208 | Number16 | número |  | V80 ✓ | V208 ✓ | V208 ✓ |
| 209 | Number17 | número |  | V81 ✓ | V209 ✓ | V209 ✓ |
| 210 | Number18 | número |  | V82 ✓ | V210 ✓ | V210 ✓ |
| 211 | Number19 | número |  | V83 ✓ | V211 ✓ | V211 ✓ |
| 212 | Number20 | número |  | V84 ✓ | V212 ✓ | V212 ✓ |
| 213 | Start6 | fecha-hora |  | V50 ✓ | V213 ✓ | V213 ✓ |
| 214 | Start7 | fecha-hora |  | V51 ✓ | V214 ✓ | V214 ✓ |
| 215 | Start8 | fecha-hora |  | V52 ✓ | V215 ✓ | V215 ✓ |
| 216 | Start9 | fecha-hora |  | V53 ✓ | V216 ✓ | V216 ✓ |
| 217 | Start10 | fecha-hora |  | V54 ✓ | V217 ✓ | V217 ✓ |
| 218 | Text11 | texto |  | V25 ✓ | V218 ✓ | V218 ✓ |
| 219 | Text12 | texto |  | V26 ✓ | V219 ✓ | V219 ✓ |
| 220 | Text13 | texto |  | V27 ✓ | V220 ✓ | V220 ✓ |
| 221 | Text14 | texto |  | V28 ✓ | V221 ✓ | V221 ✓ |
| 222 | Text15 | texto |  | V29 ✓ | V222 ✓ | V222 ✓ |
| 223 | Text16 | texto |  | V30 ✓ | V223 ✓ | V223 ✓ |
| 224 | Text17 | texto |  | V31 ✓ | V224 ✓ | V224 ✓ |
| 225 | Text18 | texto |  | V32 ✓ | V225 ✓ | V225 ✓ |
| 226 | Text19 | texto |  | V33 ✓ | V226 ✓ | V226 ✓ |
| 227 | Text20 | texto |  | V34 ✓ | V227 ✓ | V227 ✓ |
| 228 | Text21 | texto |  | V35 ✓ | V228 ✓ | V228 ✓ |
| 229 | Text22 | texto |  | V36 ✓ | V229 ✓ | V229 ✓ |
| 230 | Text23 | texto |  | V37 ✓ | V230 ✓ | V230 ✓ |
| 231 | Text24 | texto |  | V38 ✓ | V231 ✓ | V231 ✓ |
| 232 | Text25 | texto |  | V39 ✓ | V232 ✓ | V232 ✓ |
| 233 | Text26 | texto |  | V40 ✓ | V233 ✓ | V233 ✓ |
| 234 | Text27 | texto |  | V41 ✓ | V234 ✓ | V234 ✓ |
| 235 | Text28 | texto |  | V42 ✓ | V235 ✓ | V235 ✓ |
| 236 | Text29 | texto |  | V43 ✓ | V236 ✓ | V236 ✓ |
| 237 | Text30 | texto |  | V44 ✓ | V237 ✓ | V237 ✓ |
| 238 | Duration4 Units | unidad-tiempo |  | — | — | — |
| 239 | Duration5 Units | unidad-tiempo |  | — | — | — |
| 240 | Duration6 Units | unidad-tiempo |  | — | — | — |
| 241 | Duration7 Units | unidad-tiempo |  | — | — | — |
| 242 | Duration8 Units | unidad-tiempo |  | — | — | — |
| 243 | Duration9 Units | unidad-tiempo |  | — | — | — |
| 244 | Duration10 Units | unidad-tiempo |  | — | — | — |
| 246 | Index | entero32 |  | — | — | — |
| 247 | CV | moneda |  | — | — | — |
| 248 | Work Variance | trabajo |  | — | — | — |
| 262 | Start Variance | duración |  | — | — | — |
| 263 | Finish Variance | duración |  | — | — | — |
| 264 | Stop | fecha-hora |  | — | — | — |
| 270 | Variable Rate Units | unidad-trabajo |  | F0+52 ✓ | F0+52 ✓ | F0+44 ✓ |
| 271 | VAC | moneda |  | — | — | — |
| 275 | Fixed Material Assignment | texto |  | — | — | — |
| 276 | Resource Type | tipo-recurso |  | — | — | — |
| 279 | Hyperlink Screen Tip | texto |  | — | — | — |
| 286 | WBS | texto |  | — | — | — |
| 289 | Baseline1 Work | trabajo |  | V142 ✓ | V289 ✓ | V289 ✓ |
| 290 | Baseline1 Cost | moneda |  | V143 ✓ | V290 ✓ | V290 ✓ |
| 291 | Raw Timephased Baseline1 Work | timephased_work_list |  | — | — | — |
| 292 | Raw Timephased Baseline1 Cost | timephased_cost_list |  | — | — | — |
| 295 | Baseline1 Start | fecha-hora |  | V140 ✓ | V295 ✓ | V295 ✓ |
| 296 | Baseline1 Finish | fecha-hora |  | V141 ✓ | V296 ✓ | V296 ✓ |
| 298 | Baseline2 Work | trabajo |  | V150 ✓ | V298 ✓ | V298 ✓ |
| 299 | Baseline2 Cost | moneda |  | V151 ✓ | V299 ✓ | V299 ✓ |
| 300 | Raw Timephased Baseline2 Work | timephased_work_list |  | — | — | — |
| 301 | Raw Timephased Baseline2 Cost | timephased_cost_list |  | — | — | — |
| 304 | Baseline2 Start | fecha-hora |  | V148 ✓ | V304 ✓ | V304 ✓ |
| 305 | Baseline2 Finish | fecha-hora |  | V149 ✓ | V305 ✓ | V305 ✓ |
| 307 | Baseline3 Work | trabajo |  | V158 ✓ | V307 ✓ | V307 ✓ |
| 308 | Baseline3 Cost | moneda |  | V159 ✓ | V308 ✓ | V308 ✓ |
| 309 | Raw Timephased Baseline3 Work | timephased_work_list |  | — | — | — |
| 310 | Raw Timephased Baseline3 Cost | timephased_cost_list |  | — | — | — |
| 313 | Baseline3 Start | fecha-hora |  | V156 ✓ | V313 ✓ | V313 ✓ |
| 314 | Baseline3 Finish | fecha-hora |  | V157 ✓ | V314 ✓ | V314 ✓ |
| 316 | Baseline4 Work | trabajo |  | V166 ✓ | V316 ✓ | V316 ✓ |
| 317 | Baseline4 Cost | moneda |  | V167 ✓ | V317 ✓ | V317 ✓ |
| 318 | Raw Timephased Baseline4 Work | timephased_work_list |  | — | — | — |
| 319 | Raw Timephased Baseline4 Cost | timephased_cost_list |  | — | — | — |
| 322 | Baseline4 Start | fecha-hora |  | V164 ✓ | V322 ✓ | V322 ✓ |
| 323 | Baseline4 Finish | fecha-hora |  | V165 ✓ | V323 ✓ | V323 ✓ |
| 325 | Baseline5 Work | trabajo |  | V174 ✓ | V325 ✓ | V325 ✓ |
| 326 | Baseline5 Cost | moneda |  | V175 ✓ | V326 ✓ | V326 ✓ |
| 327 | Raw Timephased Baseline5 Work | timephased_work_list |  | — | — | — |
| 328 | Raw Timephased Baseline5 Cost | timephased_cost_list |  | — | — | — |
| 331 | Baseline5 Start | fecha-hora |  | V172 ✓ | V331 ✓ | V331 ✓ |
| 332 | Baseline5 Finish | fecha-hora |  | V173 ✓ | V332 ✓ | V332 ✓ |
| 334 | Baseline6 Work | trabajo |  | V182 ✓ | V334 ✓ | V334 ✓ |
| 335 | Baseline6 Cost | moneda |  | V183 ✓ | V335 ✓ | V335 ✓ |
| 336 | Raw Timephased Baseline6 Work | timephased_work_list |  | — | — | — |
| 337 | Raw Timephased Baseline6 Cost | timephased_cost_list |  | — | — | — |
| 340 | Baseline6 Start | fecha-hora |  | V180 ✓ | V340 ✓ | V340 ✓ |
| 341 | Baseline6 Finish | fecha-hora |  | V181 ✓ | V341 ✓ | V341 ✓ |
| 343 | Baseline7 Work | trabajo |  | V190 ✓ | V343 ✓ | V343 ✓ |
| 344 | Baseline7 Cost | moneda |  | V191 ✓ | V344 ✓ | V344 ✓ |
| 345 | Raw Timephased Baseline7 Work | timephased_work_list |  | — | — | — |
| 346 | Raw Timephased Baseline7 Cost | timephased_cost_list |  | — | — | — |
| 349 | Baseline7 Start | fecha-hora |  | V188 ✓ | V349 ✓ | V349 ✓ |
| 350 | Baseline7 Finish | fecha-hora |  | V189 ✓ | V350 ✓ | V350 ✓ |
| 352 | Baseline8 Work | trabajo |  | V198 ✓ | V352 ✓ | V352 ✓ |
| 353 | Baseline8 Cost | moneda |  | V199 ✓ | V353 ✓ | V353 ✓ |
| 354 | Raw Timephased Baseline8 Work | timephased_work_list |  | — | — | — |
| 355 | Raw Timephased Baseline8 Cost | timephased_cost_list |  | — | — | — |
| 358 | Baseline8 Start | fecha-hora |  | V196 ✓ | V358 ✓ | V358 ✓ |
| 359 | Baseline8 Finish | fecha-hora |  | V197 ✓ | V359 ✓ | V359 ✓ |
| 361 | Baseline9 Work | trabajo |  | V206 ✓ | V361 ✓ | V361 ✓ |
| 362 | Baseline9 Cost | moneda |  | V207 ✓ | V362 ✓ | V362 ✓ |
| 363 | Raw Timephased Baseline9 Work | timephased_work_list |  | — | — | — |
| 364 | Raw Timephased Baseline9 Cost | timephased_cost_list |  | — | — | — |
| 367 | Baseline9 Start | fecha-hora |  | V204 ✓ | V367 ✓ | V367 ✓ |
| 368 | Baseline9 Finish | fecha-hora |  | V205 ✓ | V368 ✓ | V368 ✓ |
| 370 | Baseline10 Work | trabajo |  | V214 ✓ | V370 ✓ | V370 ✓ |
| 371 | Baseline10 Cost | moneda |  | V215 ✓ | V371 ✓ | V371 ✓ |
| 372 | Raw Timephased Baseline10 Work | timephased_work_list |  | — | — | — |
| 373 | Raw Timephased Baseline10 Cost | timephased_cost_list |  | — | — | — |
| 376 | Baseline10 Start | fecha-hora |  | V212 ✓ | V376 ✓ | V376 ✓ |
| 377 | Baseline10 Finish | fecha-hora |  | V213 ✓ | V377 ✓ | V377 ✓ |
| 379 | Task Outline Number | texto |  | — | — | — |
| 381 | Enterprise Cost1 | moneda |  | — | V381 ✓ | V381 ✓ |
| 382 | Enterprise Cost2 | moneda |  | — | V382 ✓ | V382 ✓ |
| 383 | Enterprise Cost3 | moneda |  | — | V383 ✓ | V383 ✓ |
| 384 | Enterprise Cost4 | moneda |  | — | V384 ✓ | V384 ✓ |
| 385 | Enterprise Cost5 | moneda |  | — | V385 ✓ | V385 ✓ |
| 386 | Enterprise Cost6 | moneda |  | — | V386 ✓ | V386 ✓ |
| 387 | Enterprise Cost7 | moneda |  | — | V387 ✓ | V387 ✓ |
| 388 | Enterprise Cost8 | moneda |  | — | V388 ✓ | V388 ✓ |
| 389 | Enterprise Cost9 | moneda |  | — | V389 ✓ | V389 ✓ |
| 390 | Enterprise Cost10 | moneda |  | — | V390 ✓ | V390 ✓ |
| 391 | Enterprise Date1 | fecha-hora |  | — | V391 ✓ | V391 ✓ |
| 392 | Enterprise Date2 | fecha-hora |  | — | V392 ✓ | V392 ✓ |
| 393 | Enterprise Date3 | fecha-hora |  | — | V393 ✓ | V393 ✓ |
| 394 | Enterprise Date4 | fecha-hora |  | — | V394 ✓ | V394 ✓ |
| 395 | Enterprise Date5 | fecha-hora |  | — | V395 ✓ | V395 ✓ |
| 396 | Enterprise Date6 | fecha-hora |  | — | V396 ✓ | V396 ✓ |
| 397 | Enterprise Date7 | fecha-hora |  | — | V397 ✓ | V397 ✓ |
| 398 | Enterprise Date8 | fecha-hora |  | — | V398 ✓ | V398 ✓ |
| 399 | Enterprise Date9 | fecha-hora |  | — | V399 ✓ | V399 ✓ |
| 400 | Enterprise Date10 | fecha-hora |  | — | V400 ✓ | V400 ✓ |
| 401 | Enterprise Date11 | fecha-hora |  | — | V401 ✓ | V401 ✓ |
| 402 | Enterprise Date12 | fecha-hora |  | — | V402 ✓ | V402 ✓ |
| 403 | Enterprise Date13 | fecha-hora |  | — | V403 ✓ | V403 ✓ |
| 404 | Enterprise Date14 | fecha-hora |  | — | V404 ✓ | V404 ✓ |
| 405 | Enterprise Date15 | fecha-hora |  | — | V405 ✓ | V405 ✓ |
| 406 | Enterprise Date16 | fecha-hora |  | — | V406 ✓ | V406 ✓ |
| 407 | Enterprise Date17 | fecha-hora |  | — | V407 ✓ | V407 ✓ |
| 408 | Enterprise Date18 | fecha-hora |  | — | V408 ✓ | V408 ✓ |
| 409 | Enterprise Date19 | fecha-hora |  | — | V409 ✓ | V409 ✓ |
| 410 | Enterprise Date20 | fecha-hora |  | — | V410 ✓ | V410 ✓ |
| 411 | Enterprise Date21 | fecha-hora |  | — | V411 ✓ | V411 ✓ |
| 412 | Enterprise Date22 | fecha-hora |  | — | V412 ✓ | V412 ✓ |
| 413 | Enterprise Date23 | fecha-hora |  | — | V413 ✓ | V413 ✓ |
| 414 | Enterprise Date24 | fecha-hora |  | — | V414 ✓ | V414 ✓ |
| 415 | Enterprise Date25 | fecha-hora |  | — | V415 ✓ | V415 ✓ |
| 416 | Enterprise Date26 | fecha-hora |  | — | V416 ✓ | V416 ✓ |
| 417 | Enterprise Date27 | fecha-hora |  | — | V417 ✓ | V417 ✓ |
| 418 | Enterprise Date28 | fecha-hora |  | — | V418 ✓ | V418 ✓ |
| 419 | Enterprise Date29 | fecha-hora |  | — | V419 ✓ | V419 ✓ |
| 420 | Enterprise Date30 | fecha-hora |  | — | V420 ✓ | V420 ✓ |
| 421 | Enterprise Duration1 | duración |  | — | V421 ✓ | V421 ✓ |
| 422 | Enterprise Duration2 | duración |  | — | V422 ✓ | V422 ✓ |
| 423 | Enterprise Duration3 | duración |  | — | V423 ✓ | V423 ✓ |
| 424 | Enterprise Duration4 | duración |  | — | V424 ✓ | V424 ✓ |
| 425 | Enterprise Duration5 | duración |  | — | V425 ✓ | V425 ✓ |
| 426 | Enterprise Duration6 | duración |  | — | V426 ✓ | V426 ✓ |
| 427 | Enterprise Duration7 | duración |  | — | V427 ✓ | V427 ✓ |
| 428 | Enterprise Duration8 | duración |  | — | V428 ✓ | V428 ✓ |
| 429 | Enterprise Duration9 | duración |  | — | V429 ✓ | V429 ✓ |
| 430 | Enterprise Duration10 | duración |  | — | V430 ✓ | V430 ✓ |
| 441 | Enterprise Flag1 | booleano |  | — | — | — |
| 442 | Enterprise Flag2 | booleano |  | — | — | — |
| 443 | Enterprise Flag3 | booleano |  | — | — | — |
| 444 | Enterprise Flag4 | booleano |  | — | — | — |
| 445 | Enterprise Flag5 | booleano |  | — | — | — |
| 446 | Enterprise Flag6 | booleano |  | — | — | — |
| 447 | Enterprise Flag7 | booleano |  | — | — | — |
| 448 | Enterprise Flag8 | booleano |  | — | — | — |
| 449 | Enterprise Flag9 | booleano |  | — | — | — |
| 450 | Enterprise Flag10 | booleano |  | — | — | — |
| 451 | Enterprise Flag11 | booleano |  | — | — | — |
| 452 | Enterprise Flag12 | booleano |  | — | — | — |
| 453 | Enterprise Flag13 | booleano |  | — | — | — |
| 454 | Enterprise Flag14 | booleano |  | — | — | — |
| 455 | Enterprise Flag15 | booleano |  | — | — | — |
| 456 | Enterprise Flag16 | booleano |  | — | — | — |
| 457 | Enterprise Flag17 | booleano |  | — | — | — |
| 458 | Enterprise Flag18 | booleano |  | — | — | — |
| 459 | Enterprise Flag19 | booleano |  | — | — | — |
| 460 | Enterprise Flag20 | booleano |  | — | — | — |
| 461 | Enterprise Number1 | número |  | — | V461 ✓ | V461 ✓ |
| 462 | Enterprise Number2 | número |  | — | V462 ✓ | V462 ✓ |
| 463 | Enterprise Number3 | número |  | — | V463 ✓ | V463 ✓ |
| 464 | Enterprise Number4 | número |  | — | V464 ✓ | V464 ✓ |
| 465 | Enterprise Number5 | número |  | — | V465 ✓ | V465 ✓ |
| 466 | Enterprise Number6 | número |  | — | V466 ✓ | V466 ✓ |
| 467 | Enterprise Number7 | número |  | — | V467 ✓ | V467 ✓ |
| 468 | Enterprise Number8 | número |  | — | V468 ✓ | V468 ✓ |
| 469 | Enterprise Number9 | número |  | — | V469 ✓ | V469 ✓ |
| 470 | Enterprise Number10 | número |  | — | V470 ✓ | V470 ✓ |
| 471 | Enterprise Number11 | número |  | — | V471 ✓ | V471 ✓ |
| 472 | Enterprise Number12 | número |  | — | V472 ✓ | V472 ✓ |
| 473 | Enterprise Number13 | número |  | — | V473 ✓ | V473 ✓ |
| 474 | Enterprise Number14 | número |  | — | V474 ✓ | V474 ✓ |
| 475 | Enterprise Number15 | número |  | — | V475 ✓ | V475 ✓ |
| 476 | Enterprise Number16 | número |  | — | V476 ✓ | V476 ✓ |
| 477 | Enterprise Number17 | número |  | — | V477 ✓ | V477 ✓ |
| 478 | Enterprise Number18 | número |  | — | V478 ✓ | V478 ✓ |
| 479 | Enterprise Number19 | número |  | — | V479 ✓ | V479 ✓ |
| 480 | Enterprise Number20 | número |  | — | V480 ✓ | V480 ✓ |
| 481 | Enterprise Number21 | número |  | — | V481 ✓ | V481 ✓ |
| 482 | Enterprise Number22 | número |  | — | V482 ✓ | V482 ✓ |
| 483 | Enterprise Number23 | número |  | — | V483 ✓ | V483 ✓ |
| 484 | Enterprise Number24 | número |  | — | V484 ✓ | V484 ✓ |
| 485 | Enterprise Number25 | número |  | — | V485 ✓ | V485 ✓ |
| 486 | Enterprise Number26 | número |  | — | V486 ✓ | V486 ✓ |
| 487 | Enterprise Number27 | número |  | — | V487 ✓ | V487 ✓ |
| 488 | Enterprise Number28 | número |  | — | V488 ✓ | V488 ✓ |
| 489 | Enterprise Number29 | número |  | — | V489 ✓ | V489 ✓ |
| 490 | Enterprise Number30 | número |  | — | V490 ✓ | V490 ✓ |
| 491 | Enterprise Number31 | número |  | — | V491 ✓ | V491 ✓ |
| 492 | Enterprise Number32 | número |  | — | V492 ✓ | V492 ✓ |
| 493 | Enterprise Number33 | número |  | — | V493 ✓ | V493 ✓ |
| 494 | Enterprise Number34 | número |  | — | V494 ✓ | V494 ✓ |
| 495 | Enterprise Number35 | número |  | — | V495 ✓ | V495 ✓ |
| 496 | Enterprise Number36 | número |  | — | V496 ✓ | V496 ✓ |
| 497 | Enterprise Number37 | número |  | — | V497 ✓ | V497 ✓ |
| 498 | Enterprise Number38 | número |  | — | V498 ✓ | V498 ✓ |
| 499 | Enterprise Number39 | número |  | — | V499 ✓ | V499 ✓ |
| 500 | Enterprise Number40 | número |  | — | V500 ✓ | V500 ✓ |
| 501 | Enterprise Text1 | texto |  | — | V501 ✓ | V501 ✓ |
| 502 | Enterprise Text2 | texto |  | — | V502 ✓ | V502 ✓ |
| 503 | Enterprise Text3 | texto |  | — | V503 ✓ | V503 ✓ |
| 504 | Enterprise Text4 | texto |  | — | V504 ✓ | V504 ✓ |
| 505 | Enterprise Text5 | texto |  | — | V505 ✓ | V505 ✓ |
| 506 | Enterprise Text6 | texto |  | — | V506 ✓ | V506 ✓ |
| 507 | Enterprise Text7 | texto |  | — | V507 ✓ | V507 ✓ |
| 508 | Enterprise Text8 | texto |  | — | V508 ✓ | V508 ✓ |
| 509 | Enterprise Text9 | texto |  | — | V509 ✓ | V509 ✓ |
| 510 | Enterprise Text10 | texto |  | — | V510 ✓ | V510 ✓ |
| 511 | Enterprise Text11 | texto |  | — | V511 ✓ | V511 ✓ |
| 512 | Enterprise Text12 | texto |  | — | V512 ✓ | V512 ✓ |
| 513 | Enterprise Text13 | texto |  | — | V513 ✓ | V513 ✓ |
| 514 | Enterprise Text14 | texto |  | — | V514 ✓ | V514 ✓ |
| 515 | Enterprise Text15 | texto |  | — | V515 ✓ | V515 ✓ |
| 516 | Enterprise Text16 | texto |  | — | V516 ✓ | V516 ✓ |
| 517 | Enterprise Text17 | texto |  | — | V517 ✓ | V517 ✓ |
| 518 | Enterprise Text18 | texto |  | — | V518 ✓ | V518 ✓ |
| 519 | Enterprise Text19 | texto |  | — | V519 ✓ | V519 ✓ |
| 520 | Enterprise Text20 | texto |  | — | V520 ✓ | V520 ✓ |
| 521 | Enterprise Text21 | texto |  | — | V521 ✓ | V521 ✓ |
| 522 | Enterprise Text22 | texto |  | — | V522 ✓ | V522 ✓ |
| 523 | Enterprise Text23 | texto |  | — | V523 ✓ | V523 ✓ |
| 524 | Enterprise Text24 | texto |  | — | V524 ✓ | V524 ✓ |
| 525 | Enterprise Text25 | texto |  | — | V525 ✓ | V525 ✓ |
| 526 | Enterprise Text26 | texto |  | — | V526 ✓ | V526 ✓ |
| 527 | Enterprise Text27 | texto |  | — | V527 ✓ | V527 ✓ |
| 528 | Enterprise Text28 | texto |  | — | V528 ✓ | V528 ✓ |
| 529 | Enterprise Text29 | texto |  | — | V529 ✓ | V529 ✓ |
| 530 | Enterprise Text30 | texto |  | — | V530 ✓ | V530 ✓ |
| 531 | Enterprise Text31 | texto |  | — | V531 ✓ | V531 ✓ |
| 532 | Enterprise Text32 | texto |  | — | V532 ✓ | V532 ✓ |
| 533 | Enterprise Text33 | texto |  | — | V533 ✓ | V533 ✓ |
| 534 | Enterprise Text34 | texto |  | — | V534 ✓ | V534 ✓ |
| 535 | Enterprise Text35 | texto |  | — | V535 ✓ | V535 ✓ |
| 536 | Enterprise Text36 | texto |  | — | V536 ✓ | V536 ✓ |
| 537 | Enterprise Text37 | texto |  | — | V537 ✓ | V537 ✓ |
| 538 | Enterprise Text38 | texto |  | — | V538 ✓ | V538 ✓ |
| 539 | Enterprise Text39 | texto |  | — | V539 ✓ | V539 ✓ |
| 540 | Enterprise Text40 | texto |  | — | V540 ✓ | V540 ✓ |
| 545 | Enterprise Resource Outline Code1 | texto |  | — | — | — |
| 546 | Enterprise Resource Outline Code2 | texto |  | — | — | — |
| 547 | Enterprise Resource Outline Code3 | texto |  | — | — | — |
| 548 | Enterprise Resource Outline Code4 | texto |  | — | — | — |
| 549 | Enterprise Resource Outline Code5 | texto |  | — | — | — |
| 550 | Enterprise Resource Outline Code6 | texto |  | — | — | — |
| 551 | Enterprise Resource Outline Code7 | texto |  | — | — | — |
| 552 | Enterprise Resource Outline Code8 | texto |  | — | — | — |
| 553 | Enterprise Resource Outline Code9 | texto |  | — | — | — |
| 554 | Enterprise Resource Outline Code10 | texto |  | — | — | — |
| 555 | Enterprise Resource Outline Code11 | texto |  | — | — | — |
| 556 | Enterprise Resource Outline Code12 | texto |  | — | — | — |
| 557 | Enterprise Resource Outline Code13 | texto |  | — | — | — |
| 558 | Enterprise Resource Outline Code14 | texto |  | — | — | — |
| 559 | Enterprise Resource Outline Code15 | texto |  | — | — | — |
| 560 | Enterprise Resource Outline Code16 | texto |  | — | — | — |
| 561 | Enterprise Resource Outline Code17 | texto |  | — | — | — |
| 562 | Enterprise Resource Outline Code18 | texto |  | — | — | — |
| 563 | Enterprise Resource Outline Code19 | texto |  | — | — | — |
| 564 | Enterprise Resource Outline Code20 | texto |  | — | — | — |
| 565 | Enterprise Resource Outline Code21 | texto |  | — | — | — |
| 566 | Enterprise Resource Outline Code22 | texto |  | — | — | — |
| 567 | Enterprise Resource Outline Code23 | texto |  | — | — | — |
| 568 | Enterprise Resource Outline Code24 | texto |  | — | — | — |
| 569 | Enterprise Resource Outline Code25 | texto |  | — | — | — |
| 570 | Enterprise Resource Outline Code26 | texto |  | — | — | — |
| 571 | Enterprise Resource Outline Code27 | texto |  | — | — | — |
| 572 | Enterprise Resource Outline Code28 | texto |  | — | — | — |
| 573 | Enterprise Resource Outline Code29 | texto |  | — | — | — |
| 574 | Enterprise Resource Rbs | texto |  | — | — | — |
| 605 | Resource Request Type | tipo-solicitud |  | — | V605 ✓ | V605 ✓ |
| 607 | Enterprise Team Member | texto |  | — | — | — |
| 610 | Enterprise Resource Multi Value20 | texto |  | — | — | — |
| 612 | Enterprise Resource Multi Value21 | texto |  | — | — | — |
| 614 | Enterprise Resource Multi Value22 | texto |  | — | — | — |
| 616 | Enterprise Resource Multi Value23 | texto |  | — | — | — |
| 618 | Enterprise Resource Multi Value24 | texto |  | — | — | — |
| 620 | Enterprise Resource Multi Value25 | texto |  | — | — | — |
| 622 | Enterprise Resource Multi Value26 | texto |  | — | — | — |
| 624 | Enterprise Resource Multi Value27 | texto |  | — | — | — |
| 626 | Enterprise Resource Multi Value28 | texto |  | — | — | — |
| 628 | Enterprise Resource Multi Value29 | texto |  | — | — | — |
| 630 | Actual Work Protected | trabajo |  | — | V630 ✓ | V630 ✓ |
| 631 | Actual Overtime Work Protected | trabajo |  | — | V631 ✓ | V631 ✓ |
| 634 | Created | fecha-hora |  | — | V634 ✓ | V634 ✓ |
| 636 | GUID | guid |  | — | F1+0 ✓ | F1+0 ✓ |
| 637 | Assignment Task GUID | guid |  | — | F1+16 ✓ | F1+16 ✓ |
| 638 | Assignment Resource GUID | guid |  | — | F1+32 ✓ | F1+32 ✓ |
| 646 | Summary | texto |  | — | — | — |
| 668 | Owner | texto |  | — | V668 ✓ | V668 ✓ |
| 669 | Budget Work | trabajo |  | — | V669 ✓ | V669 ✓ |
| 670 | Budget Cost | moneda |  | — | V670 ✓ | V670 ✓ |
| 671 | Raw Timephased Budget Work | timephased_work_list |  | — | — | — |
| 672 | Raw Timephased Budget Cost | timephased_cost_list |  | — | — | — |
| 673 | Baseline Budget Work | trabajo |  | — | V673 ✓ | V673 ✓ |
| 674 | Baseline Budget Cost | moneda |  | — | V674 ✓ | V674 ✓ |
| 675 | Raw Timephased Baseline Budget Work | timephased_work_list |  | — | — | — |
| 676 | Raw Timephased Baseline Budget Cost | timephased_cost_list |  | — | — | — |
| 677 | Baseline1 Budget Work | trabajo |  | — | V677 ✓ | V677 ✓ |
| 678 | Baseline1 Budget Cost | moneda |  | — | V678 ✓ | V678 ✓ |
| 679 | Raw Timephased Baseline1 Budget Work | timephased_work_list |  | — | — | — |
| 680 | Raw Timephased Baseline1 Budget Cost | timephased_cost_list |  | — | — | — |
| 681 | Baseline2 Budget Work | trabajo |  | — | V681 ✓ | V681 ✓ |
| 682 | Baseline2 Budget Cost | moneda |  | — | V682 ✓ | V682 ✓ |
| 683 | Raw Timephased Baseline2 Budget Work | timephased_work_list |  | — | — | — |
| 684 | Raw Timephased Baseline2 Budget Cost | timephased_cost_list |  | — | — | — |
| 685 | Baseline3 Budget Work | trabajo |  | — | V685 ✓ | V685 ✓ |
| 686 | Baseline3 Budget Cost | moneda |  | — | V686 ✓ | V686 ✓ |
| 687 | Raw Timephased Baseline3 Budget Work | timephased_work_list |  | — | — | — |
| 688 | Raw Timephased Baseline3 Budget Cost | timephased_cost_list |  | — | — | — |
| 689 | Baseline4 Budget Work | trabajo |  | — | V689 ✓ | V689 ✓ |
| 690 | Baseline4 Budget Cost | moneda |  | — | V690 ✓ | V690 ✓ |
| 691 | Raw Timephased Baseline4 Budget Work | timephased_work_list |  | — | — | — |
| 692 | Raw Timephased Baseline4 Budget Cost | timephased_cost_list |  | — | — | — |
| 693 | Baseline5 Budget Work | trabajo |  | — | V693 ✓ | V693 ✓ |
| 694 | Baseline5 Budget Cost | moneda |  | — | V694 ✓ | V694 ✓ |
| 695 | Raw Timephased Baseline5 Budget Work | timephased_work_list |  | — | — | — |
| 696 | Raw Timephased Baseline5 Budget Cost | timephased_cost_list |  | — | — | — |
| 697 | Baseline6 Budget Work | trabajo |  | — | V697 ✓ | V697 ✓ |
| 698 | Baseline6 Budget Cost | moneda |  | — | V698 ✓ | V698 ✓ |
| 699 | Raw Timephased Baseline6 Budget Work | timephased_work_list |  | — | — | — |
| 700 | Raw Timephased Baseline6 Budget Cost | timephased_cost_list |  | — | — | — |
| 701 | Baseline7 Budget Work | trabajo |  | — | V701 ✓ | V701 ✓ |
| 702 | Baseline7 Budget Cost | moneda |  | — | V702 ✓ | V702 ✓ |
| 703 | Raw Timephased Baseline7 Budget Work | timephased_work_list |  | — | — | — |
| 704 | Raw Timephased Baseline7 Budget Cost | timephased_cost_list |  | — | — | — |
| 705 | Baseline8 Budget Work | trabajo |  | — | V705 ✓ | V705 ✓ |
| 706 | Baseline8 Budget Cost | moneda |  | — | V706 ✓ | V706 ✓ |
| 707 | Raw Timephased Baseline8 Budget Work | timephased_work_list |  | — | — | — |
| 708 | Raw Timephased Baseline8 Budget Cost | timephased_cost_list |  | — | — | — |
| 709 | Baseline9 Budget Work | trabajo |  | — | V709 ✓ | V709 ✓ |
| 710 | Baseline9 Budget Cost | moneda |  | — | V710 ✓ | V710 ✓ |
| 711 | Raw Timephased Baseline9 Budget Work | timephased_work_list |  | — | — | — |
| 712 | Raw Timephased Baseline9 Budget Cost | timephased_cost_list |  | — | — | — |
| 713 | Baseline10 Budget Work | trabajo |  | — | V713 ✓ | V713 ✓ |
| 714 | Baseline10 Budget Cost | moneda |  | — | V714 ✓ | V714 ✓ |
| 715 | Raw Timephased Baseline10 Budget Work | timephased_work_list |  | — | — | — |
| 716 | Raw Timephased Baseline10 Budget Cost | timephased_cost_list |  | — | — | — |

### Asignaciones: numeración alternativa

En algunos archivos MPP14 el mapa de campos y la lista de alias de asignaciones citan campos personalizados con el
bit `0x4000` encendido en el ID. En ese caso el ID completo (16 bits, con el bit incluido) no se busca en la tabla de
arriba: los 12 bits bajos son un índice en esta otra numeración. **(Sin verificar con muestras: ningún mapa observado
usa estos identificadores.)**

| Índice | Campo | Tipo |
|---:|---|---|
| 10 | Flag1 | booleano |
| 11 | Flag2 | booleano |
| 12 | Flag3 | booleano |
| 13 | Flag4 | booleano |
| 14 | Flag5 | booleano |
| 15 | Flag6 | booleano |
| 16 | Flag7 | booleano |
| 17 | Flag8 | booleano |
| 18 | Flag9 | booleano |
| 19 | Flag10 | booleano |
| 20 | Flag11 | booleano |
| 21 | Flag12 | booleano |
| 22 | Flag13 | booleano |
| 23 | Flag14 | booleano |
| 24 | Flag15 | booleano |
| 25 | Flag16 | booleano |
| 26 | Flag17 | booleano |
| 27 | Flag18 | booleano |
| 28 | Flag19 | booleano |
| 29 | Flag20 | booleano |
| 30 | Cost1 | moneda |
| 31 | Cost2 | moneda |
| 32 | Cost3 | moneda |
| 33 | Cost4 | moneda |
| 34 | Cost5 | moneda |
| 35 | Cost6 | moneda |
| 36 | Cost7 | moneda |
| 37 | Cost8 | moneda |
| 38 | Cost9 | moneda |
| 39 | Cost10 | moneda |
| 40 | Duration1 | duración |
| 41 | Duration2 | duración |
| 42 | Duration3 | duración |
| 43 | Duration4 | duración |
| 44 | Duration5 | duración |
| 45 | Duration6 | duración |
| 46 | Duration7 | duración |
| 47 | Duration8 | duración |
| 48 | Duration9 | duración |
| 49 | Duration10 | duración |
| 50 | Finish1 | fecha-hora |
| 51 | Finish2 | fecha-hora |
| 52 | Finish3 | fecha-hora |
| 53 | Finish4 | fecha-hora |
| 54 | Finish5 | fecha-hora |
| 55 | Finish6 | fecha-hora |
| 56 | Finish7 | fecha-hora |
| 57 | Finish8 | fecha-hora |
| 58 | Finish9 | fecha-hora |
| 59 | Finish10 | fecha-hora |
| 60 | Number1 | número |
| 61 | Number2 | número |
| 62 | Number3 | número |
| 63 | Number4 | número |
| 64 | Number5 | número |
| 65 | Number6 | número |
| 66 | Number7 | número |
| 67 | Number8 | número |
| 68 | Number9 | número |
| 69 | Number10 | número |
| 70 | Number11 | número |
| 71 | Number12 | número |
| 72 | Number13 | número |
| 73 | Number14 | número |
| 74 | Number15 | número |
| 75 | Number16 | número |
| 76 | Number17 | número |
| 77 | Number18 | número |
| 78 | Number19 | número |
| 79 | Number20 | número |
| 90 | Start1 | fecha-hora |
| 91 | Start2 | fecha-hora |
| 92 | Start3 | fecha-hora |
| 93 | Start4 | fecha-hora |
| 94 | Start5 | fecha-hora |
| 95 | Start6 | fecha-hora |
| 96 | Start7 | fecha-hora |
| 97 | Start8 | fecha-hora |
| 98 | Start9 | fecha-hora |
| 99 | Start10 | fecha-hora |
| 100 | Text1 | texto |
| 101 | Text2 | texto |
| 102 | Text3 | texto |
| 103 | Text4 | texto |
| 104 | Text5 | texto |
| 105 | Text6 | texto |
| 106 | Text7 | texto |
| 107 | Text8 | texto |
| 108 | Text9 | texto |
| 109 | Text10 | texto |
| 110 | Text11 | texto |
| 111 | Text12 | texto |
| 112 | Text13 | texto |
| 113 | Text14 | texto |
| 114 | Text15 | texto |
| 115 | Text16 | texto |
| 116 | Text17 | texto |
| 117 | Text18 | texto |
| 118 | Text19 | texto |
| 119 | Text20 | texto |
| 120 | Text21 | texto |
| 121 | Text22 | texto |
| 122 | Text23 | texto |
| 123 | Text24 | texto |
| 124 | Text25 | texto |
| 125 | Text26 | texto |
| 126 | Text27 | texto |
| 127 | Text28 | texto |
| 128 | Text29 | texto |
| 129 | Text30 | texto |
