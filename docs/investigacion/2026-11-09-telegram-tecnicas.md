# Técnicas de fluidez de Telegram Desktop aplicadas a PinDesk (9-nov-2026)

Estudio de tdesktop (GPL-3: **solo ideas**, nada de su código) comparado con PinDesk tras las fases 1 y 2 de
rendimiento. Amplía `2026-09-15-telegram-desktop-estructura.md` §f. Los números de línea son del 9-nov.

## Cómo se abre hoy un chat
`abrir_proyecto` (`apps/pindesk/src/ventana_chat.rs` ~10000) hace todo de golpe en el hilo de la ventana:
`completar_hojas`, lee y parsea todo `guardados.jsonl` (`cuaderno.rs` ~688), `pdf_en_chat::para_el_chat`,
ordena, `Vistas::al_abrir` abre la cabecera de cada foto (`vistas.rs` ~211-235). El primer fotograma mide
todos los mensajes (`ventana_chat.rs` ~6811-6866). Cada cambio de ancho, paso de redimensionar y relectura
de fuera (`releer_lo_abierto` ~849-907, tras cada sincronización) vuelve a medirlo todo.

## Lo que PinDesk ya hace igual o mejor
Pintar solo lo visible (`historial::visibles`), medir sucio por mensaje (`Colocado`, `remedir`), ancla de
desplazamiento, vistas perezosas con cupo por RAM, miniaturas decodificadas en hilo con reducción WIC,
ritmo al vblank (`reloj_pantalla`), devolver memoria de vídeo detrás, rueda suave solo con rueda de muescas,
picos de la onda guardados.

## Técnicas por prioridad
- **P1 Mapa de cada vista a su tamaño.** Telegram prepara cada imagen/medio a su tamaño exacto y solo lo
  copia. PinDesk repinta cada `Orden` vectorial en cada fotograma (`pintar_lienzo` ~11657-11760; cada
  polígono crea un `ID2D1PathGeometry`, `lienzo.rs` ~1453). Plan: `pindesk-render/src/mapa_de_vista.rs`
  (`CachePorPeso<(clave, w, h), ID2D1Bitmap1>` con `presupuesto`), `Pintor::mapa_o_pintar` que pinta al
  mapa fuera del fotograma con `contexto_de_mascaras` (~798-830); clave = id + generación de la `Ojeada` +
  escala; limpiar al perder el dispositivo. Para lienzos, tablas, carpetas y grafito.
- **P2 Alturas sin depender del ancho y texto sin reformar.** (a) `Colocado.natural`: al cambiar el ancho
  solo se remide lo que no cabía (`natural > min(viejo, nuevo)`), lógica pura en `pindesk_ui::recolocar`.
  (b) `lienzo.rs`: quitar el ancho de la clave del texto y usar `SetMaxWidth` + `GetMetrics` sobre el mismo
  `IDWriteTextLayout`. (c) Las cachés `MAX_TEXTOS`/`MAX_PARRAFOS` se vacían enteras al llenarse
  (~312-354, 472): pasar a LRU por uso o por bytes.
- **P3 Relectura incremental.** `pindesk_ui::recolocar::diferencias(viejos, nuevos con huella)`;
  `Colocado.huellas`; `releer_lo_abierto` remide solo nuevos y cambiados. Opcional
  `cuaderno::leer_desde(offset)` para lo añadido (archivo que solo crece; si encoge, lectura entera).
- **P4 Medida progresiva al abrir e índice por id.** `Abierto.por_id: HashMap<String, usize>` (quitar el
  `iter().position` de las respuestas ~8739, O(N²), y los de `indice_de_codigo`, `puesto_de`). Medir desde
  abajo (o desde `donde_se_dejo`) ~3 pantallas; el resto con altura estimada (`estimada`) que se corrige
  ≤ 4 ms por vuelta, lo más cercano primero; el ancla absorbe las correcciones. `ir_a`/`donde_se_dejo`
  miden su destino antes.
- **P5 Disco fuera del hilo de la ventana.** Grupo `pindesk_sistema::fondo` (hilos =
  `Presupuesto::hilos_trabajo`), `encargar(prioridad, generacion, trabajo)`, resultados con la generación
  para descartar los viejos, despertar con `overlay::despertar`. Mover `leer_vista` (estado `EnCamino`),
  `imagen::medidas`, `musica::leer_tarjeta` y la lectura de `abrir_proyecto` (cabecera y esqueleto al
  momento).
- **P6 Caché de previas en disco con medidas y un borroso diminuto.** `<raiz>/.cache/previas/<hash>.bin`:
  medidas del original y de la previa, un 16×16 para el borroso, píxeles de la previa; escritura atómica,
  poda LRU en hilo, fuera de la sincronización. No tocar el formato de `guardados.jsonl` (compartido con
  Android).
- **P7 Ritmo de los repintados por entrada.** El chat pinta con `esperar_eventos(Some(0))` y
  `Present(0)`: un ratón de 1000 Hz da muchos fotogramas por refresco. `ritmo::conviene_esperar`: si hay
  que pintar por entrada y pasó menos de ~0,8 periodo, `esperar_fotograma` (vuelve antes si llega entrada)
  y pintar una vez con lo último.
- **P8 Repintado parcial.** `Sucio { lista, historial, caja, todo }`, mapa fuera de pantalla persistente,
  repintar solo zonas con `PushAxisAlignedClip`, `Present1` con la unión; el cursor y el medidor de voz
  solo `caja`. Opcional en `cuidadoso()`. Grande: dejar para el final.
- **P9 Nada pesado mientras se desliza.** `Desliz::en_marcha()`; durante el desliz `vistas::vuelta` solo
  lee lo visible con 2 ms y miniaturas sube 1 por fotograma; la precarga cercana 120 ms después de parar.
- **P10 Ahorro de energía.** `pindesk_ui::ahorro` (`ANIMACIONES, RUEDA_SUAVE, FONDO_VIVO, PRECARGA,
  EFECTOS`) que junta el ajuste, `presencia::ahorro_de_energia()` y `Nivel::Ligero`; desliz directo,
  fundidos al momento, precarga a la mitad, tema cosmos quieto, cursor fijo con la ventana inactiva.
- **P11 Memoria de los mensajes lejanos.** Separar en `Piezas` la geometría (siempre) de lo pintable
  (textos y layouts), que se suelta lejos y se rehace al pintar.
- **P12 Saltar a un mensaje animado.** Salto seco a una pantalla del destino y animar la última, anclado
  al destino; sin animación con P10.
- **P13 Vídeo y GIF en línea (si llegan):** póster primero, solo los visibles (1–2, 0 en ahorro), el
  decodificador avanza cuando se pinta el fotograma, pausa con la ventana inactiva, tope de resolución.

## Paquetes
- **A (datos y medida del historial):** P2a, P3, P4, P9 (lado del chat), P11, P12.
- **B (cachés de pintado e imágenes):** P1, P2b/c, P6.
- **C (bucle, ritmo, hilos y energía):** P5 (el grupo), P7, P10, y P8 al final.
