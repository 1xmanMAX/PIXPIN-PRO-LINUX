#!/usr/bin/env python3
"""Compone las capturas de la Microsoft Store (1920×1080) a partir de las
muestras que pintan las pruebas `#[ignore]` de `apps/pindesk` (Direct2D y
Direct3D fuera de pantalla, ver `.github/workflows/capturas-tienda.yml`).

Cada escena toma la primera muestra que exista de su lista y la pone, lo
mas grande posible, bajo un titulo corto en cada idioma, sobre un fondo
suave con sombra y esquinas redondeadas. Se sacan como mucho
`MAXIMO` escenas (las de la Store), en el orden de `ESCENAS`: primero lo mas
vistoso. Una escena sin muestra no para nada: se apunta en el informe y la
siguiente ocupa su sitio.

Uso:
    python componer.py <carpeta-con-las-muestras> <carpeta-de-salida>

Deja `<salida>/<idioma>/NN-<escena>.png`, `<salida>/hoja-<idioma>.png` (todas
juntas, para mirarlas de un vistazo) y `<salida>/informe.md`. Necesita
Pillow. Funciona igual en Windows (Segoe UI) que en Linux (DejaVu).
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ANCHO, ALTO = 1920, 1080
# Las que admite la ficha de la Store.
MAXIMO = 10

# Donde va cada cosa: el titulo, el subtitulo y la caja de la muestra (lo
# que queda debajo, con un margen).
Y_TITULO, Y_SUBTITULO = 66, 128
CAJA = (40, 172, ANCHO - 40, ALTO - 34)
# Mas grande que esto, una muestra pequena se veria borrosa.
AMPLIAR_MAX = 1.5

# (escena, muestras posibles en orden de preferencia, transparente,
#  {idioma: (titulo, subtitulo)})
# `transparente`: la muestra trae su propia forma (la barra del visor
# flotando sobre el plano, por ejemplo) y lo transparente se deja ver el
# fondo; si no, lo transparente se pinta blanco.
ESCENAS = [
    (
        "chat",
        ["chat-obra-miraflores.png", "foto-con-descripcion.png", "chat-con-la-zona.png"],
        False,
        {
            "es": ("Cada obra, un chat", "Fotos, planos, PDF, notas de voz y tablas del proyecto, juntos"),
            "en": ("Every project is a chat", "Photos, drawings, PDFs, voice notes and tables, all together"),
        },
    ),
    (
        "plano",
        ["plano-dxf-cotas.png"],
        True,
        {
            "es": ("Planos DWG y DXF al instante", "Ligeros y precisos: mide y acota sin instalar AutoCAD"),
            "en": ("DWG and DXF drawings, instantly", "Fast and precise: measure and dimension without AutoCAD"),
        },
    ),
    (
        "modelo",
        ["modelo-ifc-seccion.png"],
        True,
        {
            "es": ("Modelos IFC y Revit en 3D", "Corta el edificio con la caja de sección y míralo por dentro"),
            "en": ("IFC and Revit models in 3D", "Cut through the building with a section box"),
        },
    ),
    (
        "pdf",
        ["pdf-anotado.png", "lector-pdf-anotando.png"],
        False,
        {
            "es": ("Estudia y anota tus PDF", "Tinta, resaltador y marcadores sobre apuntes y planos"),
            "en": ("Study and mark up your PDFs", "Ink, highlighter and bookmarks on notes and drawings"),
        },
    ),
    (
        "captura",
        ["captura2-despues.png", "captura2-elegir.png"],
        False,
        {
            "es": ("Captura y anota al instante", "Zona, ventana, pantalla o scroll; copia, pinea o mándalo al chat"),
            "en": ("Capture and annotate instantly", "Region, window, full screen or scrolling; copy, pin or send to a chat"),
        },
    ),
    (
        "tareas",
        ["tareas-kanban-tienda.png", "tareas-kanban-ancho.png", "tareas-v5-tarjetas.png"],
        False,
        {
            "es": ("Tareas en Kanban o en lista", "Escríbelas como hablas: «#obra pedir arena mañana 9:00»"),
            "en": ("Tasks as a Kanban board or a list", "Type them the way you talk, with dates, lists and priorities"),
        },
    ),
    (
        "cronograma",
        ["cronograma-gantt.png"],
        False,
        {
            "es": ("Cronogramas de Primavera P6 y Project", "La Gantt con su EDT y su ruta crítica, sin instalar nada"),
            "en": ("Primavera P6 and MS Project schedules", "The Gantt chart with its WBS and critical path, nothing to install"),
        },
    ),
    (
        "asistente",
        ["chat-asistente-burbujas.png"],
        False,
        {
            "es": ("Un asistente que trabaja en tus proyectos", "Opcional, con tu propia clave de Claude o DeepSeek"),
            "en": ("An assistant that works in your projects", "Optional, with your own Claude or DeepSeek key"),
        },
    ),
    (
        "buscar",
        ["buscar2-resultados-150.png", "buscar2-resultados.png", "buscar2-resultados-dia.png"],
        False,
        {
            "es": ("Busca en todo", "También en el texto que hay dentro de tus capturas"),
            "en": ("Search everything", "Including the text inside your screenshots"),
        },
    ),
    (
        "lienzo",
        ["lienzo-en-ventana.png", "grafica-ecuaciones-y-tabla.png", "zona-papel-claro.png"],
        False,
        {
            "es": ("Un lienzo infinito", "Figuras, tinta, cotas, gráficas y tablas; exporta a PNG, SVG o PDF"),
            "en": ("An infinite canvas", "Shapes, ink, dimensions, graphs and tables; export to PNG, SVG or PDF"),
        },
    ),
    # De reserva: entran si falta alguna de las de arriba.
    (
        "timeline",
        ["timeline-estado.png", "timeline-hoy.png", "timeline-momentos.png"],
        False,
        {
            "es": ("Tu día, minuto a minuto", "Una línea de tiempo y un registro de lecciones aprendidas"),
            "en": ("Your day, minute by minute", "A timeline and a log of lessons learned"),
        },
    ),
]

# Fondo: azul del icono hacia un gris azulado muy claro.
ARRIBA = (232, 240, 252)
ABAJO = (205, 222, 247)
TINTA = (24, 33, 48)
TINTA_SUAVE = (74, 88, 110)
AZUL = (42, 122, 226)


def letra(tam: int, negrita: bool = False) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    """Segoe UI en Windows; si no, DejaVu o la de Pillow."""
    windir = os.environ.get("WINDIR", r"C:\Windows")
    dejavu = "/usr/share/fonts/truetype/dejavu/"
    if negrita:
        candidatas = [
            f"{windir}\\Fonts\\seguisb.ttf",
            f"{windir}\\Fonts\\segoeuib.ttf",
            dejavu + "DejaVuSans-Bold.ttf",
        ]
    else:
        candidatas = [f"{windir}\\Fonts\\segoeui.ttf", dejavu + "DejaVuSans.ttf"]
    for c in candidatas:
        if Path(c).exists():
            return ImageFont.truetype(c, tam)
    return ImageFont.load_default(tam)


def fondo() -> Image.Image:
    img = Image.new("RGB", (ANCHO, ALTO), ARRIBA)
    d = ImageDraw.Draw(img)
    for y in range(ALTO):
        t = y / (ALTO - 1)
        d.line([(0, y), (ANCHO, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(ARRIBA, ABAJO)))
    # Un circulo grande y muy suave del color del icono, abajo a la derecha.
    capa = Image.new("RGBA", (ANCHO, ALTO), (0, 0, 0, 0))
    ImageDraw.Draw(capa).ellipse((ANCHO - 700, ALTO - 520, ANCHO + 500, ALTO + 680), fill=AZUL + (28,))
    img.paste(capa, (0, 0), capa)
    return img


def medida_en_caja(ancho: int, alto: int, caja: tuple[int, int, int, int] = CAJA) -> tuple[int, int, float]:
    """Lo que mide la muestra dentro de la caja: lo mas grande que quepa sin
    deformarla y sin ampliarla mas de `AMPLIAR_MAX`."""
    cw, ch = caja[2] - caja[0], caja[3] - caja[1]
    escala = min(cw / ancho, ch / alto, AMPLIAR_MAX)
    return max(1, round(ancho * escala)), max(1, round(alto * escala)), escala


def redondear(img: Image.Image, radio: int) -> Image.Image:
    mascara = Image.new("L", img.size, 0)
    ImageDraw.Draw(mascara).rounded_rectangle((0, 0, img.width - 1, img.height - 1), radio, fill=255)
    out = img.copy()
    alfa = out.getchannel("A")
    out.putalpha(Image.composite(alfa, mascara, mascara))
    return out


def texto_que_cabe(d: ImageDraw.ImageDraw, texto: str, tam: int, negrita: bool, ancho: int):
    """La letra mas grande (hasta `tam`) con la que el texto cabe en `ancho`."""
    while tam > 18:
        f = letra(tam, negrita)
        if d.textlength(texto, font=f) <= ancho:
            return f
        tam -= 2
    return letra(tam, negrita)


def componer(muestra: Path, titulo: str, subtitulo: str, transparente: bool) -> Image.Image:
    lienzo = fondo().convert("RGBA")
    d = ImageDraw.Draw(lienzo)
    d.text((ANCHO // 2, Y_TITULO), titulo, font=texto_que_cabe(d, titulo, 62, True, ANCHO - 120), fill=TINTA, anchor="mm")
    d.text(
        (ANCHO // 2, Y_SUBTITULO),
        subtitulo,
        font=texto_que_cabe(d, subtitulo, 32, False, ANCHO - 160),
        fill=TINTA_SUAVE,
        anchor="mm",
    )

    app = Image.open(muestra).convert("RGBA")
    if not transparente:
        # Fondo blanco bajo las transparencias (las muestras con alfa).
        base = Image.new("RGBA", app.size, (255, 255, 255, 255))
        app = Image.alpha_composite(base, app)
    w, h, _ = medida_en_caja(app.width, app.height)
    app = app.resize((w, h), Image.LANCZOS)
    if not transparente:
        app = redondear(app, 14)
    x = CAJA[0] + (CAJA[2] - CAJA[0] - w) // 2
    y = CAJA[1] + (CAJA[3] - CAJA[1] - h) // 2
    # La sombra, con la forma de la muestra (su alfa), algo mas abajo.
    sombra = Image.new("RGBA", (ANCHO, ALTO), (0, 0, 0, 0))
    forma = Image.new("RGBA", app.size, (20, 40, 80, 0))
    forma.putalpha(app.getchannel("A").point(lambda a: a * 80 // 255))
    sombra.alpha_composite(forma, (x, y + 12))
    sombra = sombra.filter(ImageFilter.GaussianBlur(20))
    lienzo = Image.alpha_composite(lienzo, sombra)
    lienzo.alpha_composite(app, (x, y))
    return lienzo.convert("RGB")


def hoja(imagenes: list[Path], destino: Path) -> None:
    """Todas las compuestas en una hoja de 3 columnas, para mirarlas."""
    if not imagenes:
        return
    col, lado = 3, (640, 360)
    filas = (len(imagenes) + col - 1) // col
    h = Image.new("RGB", (lado[0] * col, lado[1] * filas), (255, 255, 255))
    for i, p in enumerate(imagenes):
        with Image.open(p) as im:
            h.paste(im.resize(lado, Image.LANCZOS), ((i % col) * lado[0], (i // col) * lado[1]))
    h.save(destino, optimize=True)


def indice(carpeta: Path) -> dict[str, Path]:
    """Nombre -> ruta de todas las PNG bajo la carpeta (la mas reciente gana)."""
    vistos: dict[str, Path] = {}
    for p in sorted(carpeta.rglob("*.png"), key=lambda p: p.stat().st_mtime):
        vistos[p.name] = p
    return vistos


def elegir(muestras: dict[str, Path]) -> tuple[list[tuple[str, Path, bool, dict]], list[str]]:
    """Las escenas que salen (como mucho `MAXIMO`, en su orden) y lo que
    falta."""
    salen, faltan = [], []
    for escena, posibles, transparente, textos in ESCENAS:
        elegida = next((muestras[m] for m in posibles if m in muestras), None)
        if elegida is None:
            faltan.append(f"{escena} (buscaba {', '.join(posibles)})")
        elif len(salen) < MAXIMO:
            salen.append((escena, elegida, transparente, textos))
    return salen, faltan


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    entrada, salida = Path(sys.argv[1]), Path(sys.argv[2])
    salida.mkdir(parents=True, exist_ok=True)
    muestras = indice(entrada)
    salen, faltan = elegir(muestras)
    informe = ["# Capturas para la Store", "", f"Muestras encontradas: {len(muestras)}", ""]
    informe += ["| # | Escena | Muestra usada | Tamaño original | Escala |", "|---|---|---|---|---|"]
    hechas: dict[str, list[Path]] = {}
    for n, (escena, elegida, transparente, textos) in enumerate(salen, start=1):
        with Image.open(elegida) as im:
            tam = f"{im.width}×{im.height}"
            escala = medida_en_caja(im.width, im.height)[2]
        for idioma, (titulo, sub) in textos.items():
            destino = salida / idioma / f"{n:02d}-{escena}.png"
            destino.parent.mkdir(parents=True, exist_ok=True)
            componer(elegida, titulo, sub, transparente).save(destino, optimize=True)
            hechas.setdefault(idioma, []).append(destino)
        informe.append(f"| {n:02d} | {escena} | `{elegida.name}` | {tam} | {escala:.2f} |")
    for idioma, lista in hechas.items():
        hoja(lista, salida / f"hoja-{idioma}.png")
    if faltan:
        informe += ["", "Sin muestra:", ""] + [f"- {f}" for f in faltan]
    informe += ["", "Todas las muestras:", ""] + [f"- `{k}`" for k in sorted(muestras)]
    (salida / "informe.md").write_text("\n".join(informe) + "\n", encoding="utf-8")
    print("\n".join(informe[: 6 + len(salen) + (len(faltan) + 3 if faltan else 0)]))
    if not salen:
        print("::warning::ninguna escena tenia muestra")
    return 0


if __name__ == "__main__":
    sys.exit(main())
