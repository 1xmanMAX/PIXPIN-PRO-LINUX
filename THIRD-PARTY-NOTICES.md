# Avisos de terceros

PinDesk (antes PixPin Max) incluye código traducido a Rust de los siguientes proyectos, bajo sus licencias.

## Excalidraw

Módulos: `crates/pindesk-motor2d/src/tinta/{mod.rs,laser.rs}`, `crates/pindesk-render/src/tinta.rs`, `crates/pindesk-render/src/iconos_excalidraw.rs` (iconos de `packages/excalidraw/components/icons.tsx`; algunos de Tabler Icons, MIT).

MIT License

Copyright (c) 2020 Excalidraw

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## perfect-freehand

Módulo: `crates/pindesk-motor2d/src/tinta/freehand.rs`.

MIT License

Copyright (c) 2021 Stephen Ruiz Ltd

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Material Icons (Google)

Módulos: `crates/pindesk-render/src/icono/material.rs` y los iconos de `apps/pindesk/src/sincronizar.rs`: trazados `d` de `src/<grupo>/<nombre>/materialicons/24px.svg` del repositorio `google/material-design-icons`, los mismos `Icons.Filled.*` que usa PixPin Android.

Apache License 2.0 — Copyright Google LLC. Texto completo en <https://www.apache.org/licenses/LICENSE-2.0>. Los iconos se usan sin modificar.

## Indra OCR (Datalab)

Módulos: `crates/pindesk-indra/src/*` — traducción a Rust (pasando por el puerto de Kotlin de Escáner Pro Max) de `indra_ocr` v1.1.2 de `github.com/datalab-to/indra` (commit `e20355319b5a`): `pipeline.py`, `det_post.py`, `rec_preproc.py`, `line_mask.py`, `lm.py`, `order_post.py`, `layout_post.py` y `vocab.py`. Cambios: en Rust, sin OpenCV (las operaciones de imagen están reescritas), solo el reconocedor latino, preparación de la página, líneas dudosas y corrección con diccionario añadidas.

Apache License 2.0 — Copyright Datalab. Texto completo en `crates/pindesk-indra/LICENCIA-INDRA.txt`.

**Los pesos del modelo no van con PixPin.** Son de Datalab (`huggingface.co/datalab-to/indra-ocr`, etiqueta v1.1.0) con licencia OpenRAIL-M modificada: gratis para uso personal, investigación y empresas con menos de 20 M$ de ingresos o de financiación que no compitan con Datalab; cualquier otro uso comercial necesita su licencia. El usuario los baja él mismo desde Ajustes (ver `docs/ocr.md`).

## Diccionario español hunspell (RLA-ES)

`es_ES.aff` y `es_ES.dic` de RLA-ES (Santiago Bosio y colaboradores, <https://github.com/sbosio/rla-es>) tal como los distribuye LibreOffice (`LibreOffice/dictionaries`, etiqueta `libreoffice-25.8.2.2`), sin modificar. Triple licencia GPL 3+ / LGPL 3+ / MPL 1.1+; PixPin los usa bajo la MPL. No van con PixPin: se bajan junto al lector Indra.

## ONNX Runtime (Microsoft)

En los Windows que no traen `onnxruntime.dll`, PixPin baja la oficial 1.31.0 (release de `microsoft/onnxruntime`) sin modificar. MIT License — Copyright (c) Microsoft Corporation.

## Silero VAD y Smart Turn (la llamada con IA)

**No van con PixPin**: se bajan la primera vez que se contesta una llamada con IA (o desde Ajustes › Voz) a `<datos>\turnos`, de sus fuentes oficiales en una versión fija y comprobados con su SHA-256 (`crates/pindesk-voz/src/llamada/modelos.rs`), y se corren con el ONNX Runtime del sistema.

- `silero_vad.onnx` v5.1.2 (`github.com/snakers4/silero-vad`). MIT License — Copyright (c) 2020-present Silero Team.
- `smart-turn-v3.2-cpu.onnx` (`huggingface.co/pipecat-ai/smart-turn-v3`, revisión `f766f81d`). BSD 2-Clause License — Copyright (c) 2024–2025, Daily.

Las ideas de los turnos (el fin de frase que aprende, la respuesta adelantada, bajar la voz mientras se decide si le hablan encima) salen de LiveKit Agents (Apache-2.0) y Pipecat (BSD-2-Clause), reescritas en `crates/pindesk-voz/src/llamada/`; no se copia código suyo.

## TinyASR (el motor de voz a texto de fábrica)

Módulo: `librerias/voz-tinyasr/tinyasr/`, de <https://github.com/dkaraush/tinyasr> (commit `388ffb2`, 31-dic-2026), sin cambios y enlazado en PinDesk. Apache License 2.0; texto completo en `librerias/voz-tinyasr/tinyasr/LICENSE` y en <https://www.apache.org/licenses/LICENSE-2.0>. Sus modelos (misma licencia, entrenados sobre todo con YODAS v3 de ESPnet, CC BY 3.0) no van con PinDesk: se bajan la primera vez, con Silero VAD (MIT, arriba).

## Pokka TTS (la voz que habla)

Módulo: `librerias/voz-pokka/pokka-core/`, de <https://github.com/bgub/pokka> (Ben Gubler, commit `2a3e42b8`, 29-dic-2026), con los cambios que dice `librerias/voz-pokka/PROCEDENCIA.md` y enlazado en PinDesk. Apache License 2.0; texto completo en `librerias/voz-pokka/pokka-core/LICENSE` y en <https://www.apache.org/licenses/LICENSE-2.0>. No lleva `espeak`.

El modelo (`pokka-mini-q8`, Apache-2.0) no va con PinDesk: se baja de <https://huggingface.co/bgub/pokka>, en una revisión fija y comprobado con su SHA-256. Usa **Kyutai Mimi** (Kyutai, CC BY 4.0, <https://huggingface.co/kyutai/mimi>), los diccionarios de **Misaki** (hexgrad, Apache-2.0) e **ipa-dict** (MIT).

Las voces que trae son huellas hechas por Ben Gubler de grabaciones de personas de verdad, sin cambios:

- `es` y `es-m` (locutores 1540 y 1551, es_419), `it` (1587) y `pt` (1516): **FLEURS-R**, Yuma Koizumi et al., «FLEURS-R: A
  Restored Multilingual Speech Corpus for Generation Tasks», Google. CC BY 4.0.
- `en-us-m` (locutor 5105): **LibriSpeech**, Vassil Panayotov et al., mejorado por Kyutai (`kyutai/librispeech-enhanced-voice-prompts`). CC BY 4.0.
- `en-gb-f` (p229) y `en-gb-m` (p226): **CSTR VCTK Corpus**, Junichi Yamagishi et al., Universidad de Edimburgo, mejorado por Kyutai. CC BY 4.0.
- `fr`: **SIWIS French Speech Synthesis Database**, Junichi Yamagishi et al., Universidad de Edimburgo. CC BY 4.0.
- `de`: **Thorsten-Voice**, Thorsten Müller. CC BY 4.0.
- `en-us-f` (donante 3973): **Kyutai TTS Voices**, donaciones de voz. CC0 1.0.

CC BY 4.0: <https://creativecommons.org/licenses/by/4.0/>.

## Calculator PROMAX (promax-core)

Módulo: `crates/promax-core` (copia sin modificar del motor de álgebra de Calculator PROMAX, del mismo autor; ver su `PROCEDENCIA.md`). MIT License — Copyright (c) 2026 Calculator PROMAX contributors. El texto completo está en `crates/promax-core/LICENSE`.

## rvt-rs (lector-rvt)

Módulos: `librerias/lector-rvt/crates/lector-rvt/src/esquema.rs` (la gramática de `Formats/Latest`, de `src/formats.rs`) y `librerias/lector-rvt/crates/lector-rvt/src/niveles.rs` (el bloque de nombre y cota de los niveles, de `src/partition_level_records.rs`), adaptados de rvt-rs (<https://github.com/DrunkOnJava/rvt-rs>, revisión `120e2f9`). Apache License 2.0 — Copyright 2026 Griffin Long. El texto completo está en `librerias/lector-rvt/LICENSE-APACHE` y los avisos en `librerias/lector-rvt/NOTICE`; el resto de lector-rvt es propio y lo que se aprendió del formato está acreditado en `docs/formato-rvt.md`. lector-rvt se enlaza en PinDesk (`crates/pindesk-bim`, por ruta): estos dos archivos van con él; rvt-rs ya no es una dependencia (desde el 9-nov-2026).

Texto completo de la licencia también en <https://www.apache.org/licenses/LICENSE-2.0>. El aviso de rvt-rs:

```
rvt-rs — open reader for Autodesk Revit files
Copyright 2026 Griffin Long
https://github.com/DrunkOnJava/rvt-rs
Licensed under the Apache License, Version 2.0.

"Autodesk" and "Revit" are registered trademarks of Autodesk, Inc.
This project is not affiliated with, endorsed by, or sponsored by Autodesk.
```

Lo mismo vale para lector-rvt y PinDesk.

## LASzip y laz-rs (lector-nubes)

Módulo: `librerias/lector-nubes/src/laz.rs` (la descompresión de las nubes de puntos LAZ): el algoritmo de LASzip —el descodificador aritmético, sus modelos y las tablas de contextos por retorno— reescrito en Rust mirando estas dos bibliotecas. No son dependencias de PinDesk; el resto de lector-nubes es propio (ver su `PROCEDENCIA.md`).

- LASzip (<https://github.com/LASzip/LASzip>). Copyright 2007-2022, rapidlasso GmbH (Martin Isenburg). Apache License 2.0.
- laz-rs (<https://github.com/laz-rs/laz-rs>). Copyright Thomas Montaigu. Apache License 2.0.

Texto completo de la licencia en `librerias/lector-rvt/LICENSE-APACHE` y en <https://www.apache.org/licenses/LICENSE-2.0>.

## Dark Reader

Módulo: `crates/pindesk-navegar/src/guiones/noche_encender.js` (el tema oscuro de las páginas del navegador del agente, «Navegar», como en Android 0.222): una reimplementación compacta de los algoritmos de color del «dynamic theme» de Dark Reader (`src/inject/dynamic-theme/modify-colors.ts`: polos de fondo y texto, límites de luz en HSL, tonos de los grises y ajustes del amarillo y el azul). https://github.com/darkreader/darkreader

MIT License

Copyright (c) 2026 Dark Reader Ltd.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## SQLite (rusqlite 0.32.1, libsqlite3-sys 0.30.1)

Módulo: `crates/pindesk-almacen` (el almacén de mensajes). `rusqlite` y
`libsqlite3-sys` son MIT; con la característica `bundled` traen el código de
SQLite, que es de **dominio público** (https://sqlite.org/copyright.html), y
lo compilan con `cc`. No se cargan extensiones.

